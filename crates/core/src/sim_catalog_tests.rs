//! Tests of picking an iOS twin's device.

use super::pick;
use crate::code::Code;

fn runtime(version: &str, available: bool, types: &[&str]) -> String {
    let types: Vec<String> = types
        .iter()
        .map(|n| {
            format!(
                r#"{{"name":"{n}","productFamily":"iPhone","identifier":"type.{}"}}"#,
                n.replace(' ', "-")
            )
        })
        .collect();
    format!(
        r#"{{"isAvailable":{available},"version":"{version}","platform":"iOS","identifier":"com.apple.CoreSimulator.SimRuntime.iOS-{}","supportedDeviceTypes":[{}]}}"#,
        version.replace('.', "-"),
        types.join(",")
    )
}

fn list(runtimes: &[String]) -> String {
    format!(r#"{{"runtimes":[{}]}}"#, runtimes.join(","))
}

#[test]
fn the_newest_available_runtime_and_its_highest_pro() {
    let json = list(&[
        runtime("26.2", true, &["iPhone 17 Pro"]),
        runtime(
            "27.0",
            true,
            &[
                "iPhone 12",
                "iPhone 18 Pro",
                "iPhone 9 Pro",
                "iPhone 18 Pro Max",
            ],
        ),
        runtime("28.0", false, &["iPhone 19 Pro"]),
    ]);
    let p = pick(&json, None).unwrap();
    assert_eq!(p.runtime, "com.apple.CoreSimulator.SimRuntime.iOS-27-0");
    assert_eq!(p.name, "iPhone 18 Pro");
    assert_eq!(p.device_type, "type.iPhone-18-Pro");
}

#[test]
fn a_named_device_type_is_taken_as_named() {
    let json = list(&[runtime("27.0", true, &["iPhone 18 Pro", "iPhone 12 mini"])]);
    assert_eq!(
        pick(&json, Some("iPhone 12 mini")).unwrap().name,
        "iPhone 12 mini"
    );
    assert_eq!(
        pick(&json, Some("iPhone 99")).unwrap_err().code,
        Code::NotFound
    );
}

#[test]
fn a_version_is_compared_by_its_numbers() {
    let json = list(&[
        runtime("27.10", true, &["iPhone 18 Pro"]),
        runtime("27.9", true, &["iPhone 17 Pro"]),
    ]);
    assert_eq!(pick(&json, None).unwrap().name, "iPhone 18 Pro");
}

#[test]
fn no_runtime_and_bad_output_say_so() {
    assert_eq!(pick(&list(&[]), None).unwrap_err().code, Code::NotFound);
    assert_eq!(pick("not json", None).unwrap_err().code, Code::Engine);
}

#[test]
fn a_download_is_read_from_what_xcode_prints() {
    use super::downloaded;
    let line = "Downloading iOS 27.0 Simulator (24A434) (arm64): 12.3% (1.04 GB of 8.46 GB)";
    assert_eq!(downloaded(line), Some((1_040_000_000, 8_460_000_000)));
    let first = "Downloading iOS 27.0 Simulator (24A434): 0.0% (0 bytes of 8,46 GB)";
    assert_eq!(downloaded(first), Some((0, 8_460_000_000)));
    let whole = "Downloading iOS 27.0 Simulator: 99.9% (850 MB of 850 MB)";
    assert_eq!(downloaded(whole), Some((850_000_000, 850_000_000)));
    for other in [
        "Finding content...",
        "Downloading iOS 27.0 Simulator (24A434): Installing...",
        "(1 GB of 0 GB)",
        "one of the many of them",
        "",
    ] {
        assert_eq!(downloaded(other), None, "{other}");
    }
}
