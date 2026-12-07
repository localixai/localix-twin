//! The language, the edition and the key a Windows image is asked for.

use super::{Edition, Lang, ProductKey};
use crate::code::Code;

#[test]
fn a_language_tag_is_read_in_any_case_and_kept_lower() {
    assert_eq!(
        Lang::parse("en-US").map(|l| l.as_str().to_owned()),
        Ok("en-us".to_owned())
    );
    for ok in ["de-de", "pt-br", "sr-latn-rs", "zh-cn", "es-419"] {
        assert!(Lang::parse(ok).is_ok(), "{ok}");
    }
}

#[test]
fn a_malformed_language_is_usage() {
    for bad in [
        "",
        "e",
        "english",
        "en_us",
        "en-",
        "-us",
        "en-us-x-y",
        "en us",
        "de-dé",
        "en-us\"",
    ] {
        assert_eq!(
            Lang::parse(bad).map_err(|e| e.code),
            Err(Code::Usage),
            "{bad:?}"
        );
    }
}

#[test]
fn windows_spells_a_tag_with_its_region_upper_and_its_script_titled() {
    let tag = |t: &str| Lang::parse(t).map(|l| l.windows_tag());
    assert_eq!(tag("en-us"), Ok("en-US".to_owned()));
    assert_eq!(tag("sr-latn-rs"), Ok("sr-Latn-RS".to_owned()));
    assert_eq!(tag("es-419"), Ok("es-419".to_owned()));
}

#[test]
fn editions_name_their_image_and_their_generic_key() {
    assert_eq!(Edition::parse("pro"), Ok(Edition::Pro));
    assert_eq!(Edition::Pro.edition_id(), "Professional");
    assert_eq!(Edition::Home.edition_id(), "Core");
    assert_eq!(Edition::Education.edition_id(), "Education");
    assert_eq!(
        Edition::Pro.generic_key().as_str(),
        "VK7JG-NPHTM-C97JM-9MPGT-3V66T"
    );
    assert_eq!(
        Edition::parse("ultimate").map_err(|e| e.code),
        Err(Code::Usage)
    );
}

#[test]
fn every_generic_key_reads_back_as_a_key() {
    for e in [Edition::Pro, Edition::Home, Edition::Education] {
        let key = e.generic_key();
        assert_eq!(ProductKey::parse(key.as_str()), Ok(key));
    }
}

#[test]
fn a_key_is_five_groups_of_five_kept_upper() {
    assert_eq!(
        ProductKey::parse("vk7jg-nphtm-c97jm-9mpgt-3v66t").map(|k| k.as_str().to_owned()),
        Ok("VK7JG-NPHTM-C97JM-9MPGT-3V66T".to_owned())
    );
    for bad in [
        "",
        "VK7JG-NPHTM-C97JM-9MPGT",
        "VK7JG-NPHTM-C97JM-9MPGT-3V66",
        "VK7JG NPHTM C97JM 9MPGT 3V66T",
        "VK7JG-NPHTM-C97JM-9MPGT-3V6<T",
    ] {
        assert_eq!(
            ProductKey::parse(bad).map_err(|e| e.code),
            Err(Code::Usage),
            "{bad:?}"
        );
    }
}
