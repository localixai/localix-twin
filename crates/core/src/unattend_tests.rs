//! The answer file: its golden bytes and its shape, read back by an XML parser.

use super::{Answers, answer_file};
use crate::win_request::{Edition, Lang, ProductKey};

fn de_home_with_key() -> Answers {
    let lang = Lang::parse("de-de").unwrap_or_else(|_| Lang::en_us());
    let key = ProductKey::parse("ABCDE-FGHIJ-KLMNO-PQRST-UVWXY").ok();
    Answers::new(lang, Edition::Home, key)
}

#[test]
fn the_same_request_gives_the_golden_bytes() {
    let en = Answers::new(Lang::en_us(), Edition::Pro, None);
    assert_eq!(
        answer_file(&en),
        include_str!("../tests/golden/autounattend-en-us-pro.xml")
    );
    assert_eq!(
        answer_file(&de_home_with_key()),
        include_str!("../tests/golden/autounattend-de-de-home-key.xml")
    );
}

/// The text of every element named `name`, in document order.
fn texts(xml: &str, name: &str) -> Vec<String> {
    roxmltree::Document::parse(xml).map_or_else(
        |e| vec![format!("not XML: {e}")],
        |doc| {
            doc.descendants()
                .filter(|n| n.has_tag_name(("urn:schemas-microsoft-com:unattend", name)))
                .map(|n| n.text().unwrap_or_default().to_owned())
                .collect()
        },
    )
}

#[test]
fn it_is_well_formed_xml_in_the_unattend_namespace() {
    let xml = answer_file(&de_home_with_key());
    let doc = roxmltree::Document::parse(&xml);
    assert!(doc.is_ok(), "{doc:?}");
    let passes: Vec<String> = doc
        .map(|d| {
            d.descendants()
                .filter(|n| n.has_tag_name("settings"))
                .filter_map(|n| n.attribute("pass").map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(passes, ["windowsPE", "specialize", "oobeSystem"]);
}

#[test]
fn the_language_is_set_in_all_three_passes_and_the_keys_are_us() {
    let xml = answer_file(&de_home_with_key());
    assert_eq!(
        texts(&xml, "UILanguage")
            .iter()
            .filter(|t| *t == "de-DE")
            .count(),
        4
    );
    assert_eq!(texts(&xml, "InputLocale"), ["0409:00000409"; 3]);
    assert_eq!(texts(&xml, "UserLocale"), ["de-DE"; 3]);
}

#[test]
fn the_edition_is_index_one_and_the_key_is_the_one_asked_for_or_generic() {
    let de = answer_file(&de_home_with_key());
    assert_eq!(
        texts(&de, "Key"),
        ["/IMAGE/INDEX", "ABCDE-FGHIJ-KLMNO-PQRST-UVWXY"]
    );
    let en = answer_file(&Answers::new(Lang::en_us(), Edition::Education, None));
    assert_eq!(
        texts(&en, "Key")[1],
        Edition::Education.generic_key().as_str()
    );
}

#[test]
fn setup_bypasses_the_checks_and_updates_nothing() {
    let xml = answer_file(&Answers::new(Lang::en_us(), Edition::Pro, None));
    let paths = texts(&xml, "Path").join("\n");
    for check in [
        "BypassTPMCheck",
        "BypassSecureBootCheck",
        "BypassRAMCheck",
        "BypassCPUCheck",
        "BypassNRO",
    ] {
        assert!(paths.contains(check), "{check}");
    }
    assert_eq!(texts(&xml, "Enable"), ["false"], "DynamicUpdate off");
    assert_eq!(texts(&xml, "WillWipeDisk"), ["true"]);
    assert_eq!(texts(&xml, "DiskID"), ["0", "0"]);
}

#[test]
fn twin_signs_in_by_itself_and_the_first_sign_in_sets_the_machine_up_in_order() {
    let xml = answer_file(&Answers::new(Lang::en_us(), Edition::Pro, None));
    assert_eq!(texts(&xml, "Username"), ["twin"]);
    assert_eq!(texts(&xml, "Group"), ["Administrators"]);
    let first = texts(&xml, "CommandLine");
    let at = |needle: &str| first.iter().position(|c| c.contains(needle));
    let order = [
        "RemoteSigned",
        "AllowDevelopmentWithoutDevLicense",
        "viogpudo",
        "LogPixels",
        "standby-timeout-ac 0",
        "Add-MpPreference",
        "schtasks /Create",
        "advfirewall",
        "AutoLogonCount",
        "schtasks /Run",
    ];
    let found: Vec<Option<usize>> = order.iter().map(|n| at(n)).collect();
    assert!(found.iter().all(Option::is_some), "{found:?} in {first:#?}");
    assert!(found.windows(2).all(|w| w[0] < w[1]), "{found:?}");
    let task = first
        .iter()
        .find(|c| c.contains("schtasks /Create"))
        .unwrap();
    assert!(
        task.contains(r#"--token-file \"C:\Program Files\localix-twin\agent.token\""#)
            && task.ends_with("--announce tcp://10.0.2.100:7001\""),
        "the agent keeps its token and announces itself (T64): {task}"
    );
    let orders: Vec<String> = texts(&xml, "Order");
    assert!(orders.iter().all(|o| o.parse::<u32>().is_ok_and(|n| n > 0)));
}

#[test]
fn the_agents_task_runs_this_twin_on_the_agents_port() {
    let xml = answer_file(&Answers::new(Lang::en_us(), Edition::Pro, None));
    let task = texts(&xml, "CommandLine")
        .into_iter()
        .find(|c| c.contains("schtasks /Create"))
        .unwrap_or_default();
    assert!(
        task.contains(r"C:\Program Files\localix-twin\twin.exe"),
        "{task}"
    );
    assert!(
        task.contains("guest serve --listen tcp://0.0.0.0:7000"),
        "{task}"
    );
    assert!(
        task.contains("/SC ONLOGON") && task.contains("/RL HIGHEST"),
        "{task}"
    );
}
