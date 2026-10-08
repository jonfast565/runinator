use super::ForeignLanguage;

#[test]
fn every_canonical_name_round_trips() {
    for language in ForeignLanguage::ALL {
        assert_eq!(ForeignLanguage::parse(language.canonical()), Some(language));
    }
}
