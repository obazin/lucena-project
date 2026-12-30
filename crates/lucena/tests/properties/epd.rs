//! What holds of any text read as an EPD record: no panic, and what is read is written back to a text that reads the same.

use lucena::Epd;

/// Checks `text` as an EPD record, strictly and leniently; the number of readings that accept it.
pub(crate) fn check(text: &str) -> usize {
    let strict = Epd::parse(text);
    let lenient = Epd::parse_lenient(text);
    if let Ok(epd) = &strict {
        assert_eq!(epd.to_string(), text);
        assert_eq!(lenient.as_ref(), Ok(epd), "{text:?} read strictly and not leniently");
    }
    let mut accepted = 0;
    for epd in [strict, lenient].into_iter().flatten() {
        accepted += 1;
        let written = epd.to_string();
        assert_eq!(Epd::parse(&written), Ok(epd), "{text:?} written as {written:?}");
    }
    accepted
}
