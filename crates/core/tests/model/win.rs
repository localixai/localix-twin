//! LS-EVID-3: the catalog picks the one file a model of it says, for any catalog; malformed
//! text is refused, never read as a file (T58); readiness holds exactly when every fact does (T57).

use proptest::prelude::*;
use twin_core::ready::{AgentReady, Facts, Verdict, Want, decide};
use twin_core::win_catalog::{Digest, pick};
use twin_core::win_request::Lang;

const ARCHES: &[&str] = &["ARM64", "arm64", "x64", "x86"];
const EDITIONS: &[&str] = &[
    "Professional",
    "professional",
    "Enterprise",
    "ProfessionalN",
];
const LANGS: &[&str] = &["en-us", "de-de", "fr-fr", "EN-US"];

fn catalog(files: &[(usize, usize, usize)]) -> String {
    let files: String = files
        .iter()
        .enumerate()
        .map(|(i, (a, e, l))| {
            format!(
                "<File><Architecture>{}</Architecture><Edition>{}</Edition><LanguageCode>{}</LanguageCode>\
                 <Size>{}</Size><Sha1>{:040x}</Sha1><FilePath>https://x/{i}.esd</FilePath></File>",
                ARCHES[*a], EDITIONS[*e], LANGS[*l], i + 1, i + 1
            )
        })
        .collect();
    format!(
        "<MCT><Catalogs><Catalog><PublishedMedia><Files>{files}</Files></PublishedMedia></Catalog></Catalogs></MCT>"
    )
}

proptest! {
    #[test]
    fn the_first_arm64_consumer_file_of_the_language_is_picked(
        files in prop::collection::vec((0..ARCHES.len(), 0..EDITIONS.len(), 0..LANGS.len()), 0..10),
        want in 0..3usize,
    ) {
        let lang = Lang::parse(LANGS[want]).unwrap();
        let model = files.iter().position(|(a, e, l)| *a < 2 && *e < 2 && LANGS[*l].eq_ignore_ascii_case(LANGS[want]));
        let got = pick(&catalog(&files), &lang);
        match model {
            Some(i) => prop_assert_eq!(got.map(|e| e.digest), Ok(Digest::Sha1(format!("{:040x}", i + 1)))),
            None => prop_assert!(got.is_err()),
        }
    }

    #[test]
    fn a_cut_or_spliced_catalog_names_only_a_file_and_digest_it_holds(cut in 0usize..600, junk in "[<>/a-zA-Z0-9 ]{0,12}") {
        let whole = catalog(&[(0, 0, 0), (1, 1, 1)]);
        let at = cut.min(whole.len());
        let (head, tail) = whole.split_at(at);
        let text = format!("{head}{junk}{tail}");
        if let Ok(esd) = pick(&text, &Lang::en_us()) {
            let Digest::Sha1(sha1) = &esd.digest else { return Err(TestCaseError::fail("not SHA-1")) };
            prop_assert!(text.contains(&format!("<FilePath>{}</FilePath>", esd.url)), "{} is in no file", esd.url);
            prop_assert!(text.to_lowercase().contains(&format!("<sha1>{sha1}</sha1>")), "{sha1} is in no file");
        }
    }

    #[test]
    fn ready_exactly_when_every_fact_holds(
        announced: bool, answered: bool, session: bool, desktop: bool, dialog: bool, drawn: bool, scale in prop::sample::select(vec![100u32, 150, 200]), mac: bool,
    ) {
        let want = if mac { Want::MACOS } else { Want::WINDOWS };
        let dialogs = if dialog { vec![twin_core::ready::Dialog { title: "t".into(), owner: "o".into() }] } else { vec![] };
        let agent = answered.then_some(AgentReady { session, desktop, dialogs, scale_percent: scale });
        let all = announced && answered && session && desktop && !dialog && (drawn || !mac) && scale == 200;
        prop_assert_eq!(decide(&want, &Facts { announced, agent, screen_drawn: drawn }) == Verdict::Ready, all);
    }
}
