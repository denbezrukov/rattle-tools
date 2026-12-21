use rattle_tools_core::{LineIndex, Position, RangeError};

const CALLER: &str = include_str!("../../../fixtures/m1/a/src/lib.rt");
const PROVIDER: &str = include_str!("../../../fixtures/m1/a/specs/Lib.antt");

fn check_all_bytes(text: &str) {
    let index = LineIndex::new(text).unwrap();
    let mut line = 0;
    let mut character = 0;
    for byte in 0..=text.len() {
        let actual = index.position(byte as u32);
        if !text.is_char_boundary(byte)
            || (text[..byte].ends_with('\r') && text[byte..].starts_with('\n'))
        {
            assert_eq!(actual, Err(RangeError::NotCharBoundary));
            continue;
        }
        let pos = Position { line, character };
        assert_eq!(actual, Ok(pos), "byte {byte}");
        assert_eq!(index.offset(pos), Ok(byte as u32));
        match text[byte..].chars().next() {
            Some('\r' | '\n') => {
                line += 1;
                character = 0;
            }
            Some(ch) => character += ch.len_utf16() as u32,
            None => break,
        }
    }
}

#[test]
fn position_round_trips() {
    for (text, starts) in [
        (CALLER, [(376, 15, 29), (740, 25, 29)]),
        (PROVIDER, [(161, 7, 11), (190, 8, 0)]),
    ] {
        for (source, extra) in [
            (text.to_owned(), 0),
            (text.replace('\n', "\r\n"), 1),
            (text.replace('\n', "\r"), 0),
        ] {
            check_all_bytes(&source);
            let index = LineIndex::new(&source).unwrap();
            for (byte, line, column) in starts {
                let start = byte + line * extra;
                assert_eq!(&source[start as usize..start as usize + 6], "larger");
                for width in [0, 6] {
                    let pos = Position {
                        line,
                        character: column + width,
                    };
                    assert_eq!(index.position(start + width), Ok(pos));
                    assert_eq!(index.offset(pos), Ok(start + width));
                }
            }
        }
    }
}

fn unescape(source: &str) -> String {
    let mut chars = source.chars();
    let mut result = String::new();
    while let Some(c) = chars.next() {
        result.push(if c == '\\' {
            match chars.next().unwrap() {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                '\\' => '\\',
                other => panic!("unknown escape {other}"),
            }
        } else {
            c
        });
    }
    result
}

fn position(s: &str) -> Position {
    let (line, character) = s.split_once(',').unwrap();
    Position {
        line: line.parse().unwrap(),
        character: character.parse().unwrap(),
    }
}

#[test]
fn boundary_policy() {
    let mut rows = include_str!("../../../fixtures/m1/positions.tsv").lines();
    assert!(rows.next().unwrap().starts_with("# positions-v1\t"));
    assert_eq!(
        rows.next().unwrap(),
        "case\ttext\tdirection\tinput\texpected"
    );
    let mut count = 0;
    for row in rows {
        let [name, source, direction, input, expected]: [&str; 5] =
            row.split('\t').collect::<Vec<_>>().try_into().unwrap();
        let text = unescape(source);
        check_all_bytes(&text);
        let index = LineIndex::new(&text).unwrap();
        let error = match expected {
            "out-of-bounds" => Some(RangeError::OutOfBounds),
            "split" => Some(RangeError::NotCharBoundary),
            _ => None,
        };
        match direction {
            "byte" => assert_eq!(
                index.position(input.parse().unwrap()),
                error.map_or_else(|| Ok(position(expected)), Err),
                "{name}"
            ),
            "position" => assert_eq!(
                index.offset(position(input)),
                error.map_or_else(|| Ok(expected.parse().unwrap()), Err),
                "{name}"
            ),
            other => panic!("unknown direction {other}"),
        }
        count += 1;
    }
    assert!(count >= 20);
}
