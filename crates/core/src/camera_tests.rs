//! The live camera's lens: checked, sized and read back.
use super::*;

#[test]
fn a_lens_is_checked_and_sized() {
    assert!(Lens::new(Some(0.5), None).is_err());
    assert!(Lens::new(None, Some("4:3")).is_err());
    let l = Lens::new(None, None).unwrap();
    assert!((l.zoom - 1.8).abs() < 1e-9);
    assert_eq!(Lens::from_json(&l.to_json()).unwrap(), l);
    assert_eq!(l.out_size(3024, 1964), (1920, 1246));
    assert_eq!(
        Lens::new(None, Some("9:16")).unwrap().out_size(3024, 1964),
        (1080, 1920)
    );
    assert_eq!(
        Lens::new(None, Some("source")).unwrap().out_size(1280, 800),
        (1280, 800)
    );
}

#[test]
fn a_preset_is_a_lens_its_options_override() {
    let short = Lens::pick(Some("short"), None, None).unwrap();
    assert_eq!((short.zoom, short.aspect), (2.2, Aspect::Tall));
    let closer = Lens::pick(Some("demo"), Some(2.5), None).unwrap();
    assert_eq!((closer.zoom, closer.aspect), (2.5, Aspect::Wide));
    assert_eq!(
        Lens::pick(None, None, None).unwrap(),
        Lens::new(None, None).unwrap()
    );
    assert!(Lens::pick(Some("cinema"), None, None).is_err());
    assert!(Lens::pick(Some("short"), Some(9.0), None).is_err());
}
