use rattle_tools_core::{RangeError, Span};

#[test]
fn pinned_inputs() {
    let caller = include_str!("../../../fixtures/m1/a/src/lib.rt");
    let provider = include_str!("../../../fixtures/m1/a/specs/Lib.antt");
    assert_eq!(caller.len(), 1_323);
    assert_eq!(provider.len(), 222);
    for source in [caller, provider] {
        assert!(!source.contains('\r'));
        assert!(source.ends_with('\n'));
    }

    assert_eq!(&caller[376..382], "larger");
    assert_eq!(&caller[740..746], "larger");
    assert_eq!(&provider[150..161], "abbrev pub ");
    assert_eq!(&provider[161..167], "larger");
    assert_eq!(&provider[190..196], "larger");
}

#[test]
fn checked_spans() {
    let text = "a≡b";
    let symbol = Span::checked(text, 1, 4).unwrap();
    assert_eq!((symbol.start(), symbol.end()), (1, 4));
    assert_eq!(&text[symbol.start() as usize..symbol.end() as usize], "≡");

    for (start, end) in [(0, 0), (1, 1), (0, 5), (5, 5)] {
        let span = Span::checked(text, start, end).unwrap();
        assert_eq!((span.start() as usize, span.end() as usize), (start, end));
    }
    assert!(Span::checked("", 0, 0).is_ok());

    assert_eq!(Span::checked(text, 4, 1), Err(RangeError::Reversed));
    for (start, end) in [(0, 6), (6, 6)] {
        assert_eq!(
            Span::checked(text, start, end),
            Err(RangeError::OutOfBounds)
        );
    }
    for (start, end) in [(2, 4), (3, 5), (1, 2), (0, 3), (2, 2)] {
        assert_eq!(
            Span::checked(text, start, end),
            Err(RangeError::NotCharBoundary)
        );
    }
    #[cfg(target_pointer_width = "64")]
    {
        let too_large = u32::MAX as usize + 1;
        assert_eq!(
            Span::checked(text, 0, too_large),
            Err(RangeError::OffsetOverflow)
        );
        assert_eq!(
            Span::checked(text, too_large, too_large),
            Err(RangeError::OffsetOverflow)
        );
    }
}
