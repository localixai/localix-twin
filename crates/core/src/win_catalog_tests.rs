//! Picking the ESD from Microsoft's media catalog.

use super::{CatalogForm, CatalogUrl, Digest, MICROSOFT_CATALOG, STATIC_ISO, fallback, pick};
use crate::code::Code;
use crate::win_request::Lang;

/// One `<File>` of a catalog.
fn file(arch: &str, edition: &str, lang: &str, sha1: &str) -> String {
    format!(
        "<File id=\"x\"><FileName>26100.{lang}.esd</FileName><LanguageCode>{lang}</LanguageCode>\
         <Edition>{edition}</Edition><Architecture>{arch}</Architecture><Size>4538168553</Size>\
         <Sha1>{sha1}</Sha1><FilePath>http://dl.delivery.mp.microsoft.com/f/{lang}.esd</FilePath></File>"
    )
}

/// A catalog holding `files`, as the cabinet's `products.xml` lays them out.
fn catalog(files: &[String]) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><MCT><Catalogs><Catalog version=\"1.7\">\
         <PublishedMedia><Files>{}</Files></PublishedMedia></Catalog></Catalogs></MCT>",
        files.concat()
    )
}

const A: &str = "0123456789abcdef0123456789abcdef01234567";
const B: &str = "89ABCDEF0123456789ABCDEF0123456789ABCDEF";

fn lang(t: &str) -> Lang {
    Lang::parse(t).unwrap_or_else(|_| Lang::en_us())
}

#[test]
fn the_arm64_consumer_file_of_the_language_is_picked() {
    let xml = catalog(&[
        file("x64", "Professional", "de-de", B),
        file("ARM64", "Enterprise", "de-de", B),
        file("ARM64", "Professional", "en-us", B),
        file("ARM64", "Professional", "de-de", A),
    ]);
    let esd = pick(&xml, &lang("de-de"));
    assert_eq!(
        esd.as_ref().map(|e| e.digest.clone()),
        Ok(Digest::Sha1(A.into()))
    );
    assert_eq!(esd.as_ref().map(|e| e.size), Ok(4_538_168_553));
    assert_eq!(
        esd.as_ref().map(|e| e.url.as_str()),
        Ok("http://dl.delivery.mp.microsoft.com/f/de-de.esd")
    );
    assert_eq!(esd.map(|e| e.cache_name()), Ok(format!("{A}.esd")));
}

#[test]
fn tags_are_read_in_any_case_and_namespace() {
    let xml = catalog(&[file("ARM64", "Professional", "en-us", B)])
        .replace("<Sha1>", "<SHA1>")
        .replace("</Sha1>", "</SHA1>")
        .replace("<MCT>", "<MCT xmlns=\"urn:x\">");
    let esd = pick(&xml, &Lang::en_us());
    assert_eq!(
        esd.map(|e| e.digest),
        Ok(Digest::Sha1(B.to_ascii_lowercase()))
    );
}

#[test]
fn a_missing_language_is_usage_naming_the_languages_there_are() {
    let xml = catalog(&[
        file("ARM64", "Professional", "fr-fr", A),
        file("ARM64", "Professional", "en-us", A),
        file("x64", "Professional", "ja-jp", A),
    ]);
    let err = pick(&xml, &lang("de-de")).map(|_| ());
    assert_eq!(err.as_ref().map_err(|e| e.code), Err(Code::Usage));
    assert!(err.is_err_and(|e| e.message.contains("en-us, fr-fr") && !e.message.contains("ja-jp")));
}

#[test]
fn a_catalog_without_an_arm64_consumer_file_is_engine() {
    let xml = catalog(&[file("x64", "Professional", "en-us", A)]);
    assert_eq!(
        pick(&xml, &Lang::en_us()).map_err(|e| e.code),
        Err(Code::Engine)
    );
}

#[test]
fn a_file_without_a_sound_digest_size_or_address_is_engine() {
    let good = file("ARM64", "Professional", "en-us", A);
    for bad in [
        good.replace(A, "abc"),
        good.replace(&format!("<Sha1>{A}</Sha1>"), ""),
        good.replace("4538168553", "0"),
        good.replace("4538168553", "lots"),
        good.replace("http://dl", "ftp://dl"),
        good.replace("http://dl", "http://d l"),
    ] {
        assert_eq!(
            pick(&catalog(&[bad]), &Lang::en_us()).map_err(|e| e.code),
            Err(Code::Engine)
        );
    }
}

#[test]
fn text_that_is_no_xml_is_engine() {
    for bad in ["", "MSCF", "<MCT><File>", "not xml at all"] {
        assert_eq!(
            pick(bad, &Lang::en_us()).map_err(|e| e.code),
            Err(Code::Engine),
            "{bad:?}"
        );
    }
}

#[test]
fn a_catalog_comes_over_https_or_from_this_macs_loopback() {
    for ok in [
        MICROSOFT_CATALOG,
        "https://mirror.example/products.cab",
        "http://127.0.0.1:8080/products.xml",
        "http://localhost/c.cab",
        "http://[::1]:9/c",
    ] {
        assert!(CatalogUrl::parse(ok).is_ok(), "{ok}");
    }
    for bad in [
        "http://example.com/c.cab",
        "http://127.0.0.1.example.com/c",
        "http://127.0.0.1@example.com/c",
        "ftp://127.0.0.1/c",
        "file:///tmp/c.xml",
        "https://",
        "",
    ] {
        assert_eq!(
            CatalogUrl::parse(bad).map_err(|e| e.code),
            Err(Code::Engine),
            "{bad}"
        );
    }
    assert!(CatalogUrl::microsoft().is_microsoft());
    assert!(CatalogUrl::parse("https://x.example/c").is_ok_and(|c| !c.is_microsoft()));
}

#[test]
fn a_cabinet_is_told_from_the_xml_by_its_first_bytes() {
    assert_eq!(CatalogForm::sniff(b"MSCF\0\0\0\0"), CatalogForm::Cab);
    assert_eq!(CatalogForm::sniff(b"<?xml"), CatalogForm::Xml);
    assert_eq!(CatalogForm::sniff(b""), CatalogForm::Xml);
}

#[test]
fn only_english_falls_back_to_the_pinned_iso() {
    assert_eq!(fallback(&Lang::en_us()), Some(STATIC_ISO));
    assert_eq!(fallback(&lang("de-de")), None);
    assert!(STATIC_ISO.url.starts_with("https://"));
    assert!(matches!(STATIC_ISO.digest(), Digest::Sha256(d) if d.len() == 64));
}
