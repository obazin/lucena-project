//! The position a game's `FEN` tag gives, read as loosely as stored games write it.

use lucena::{FenError, FenSyntaxError, Position, Setup};

/// Reads the position of a `FEN` tag's value: the fields separated by blanks or `_`, the ones missing after the placement taken as White to move, no castling right, no en passant square and new counters, and the castling rights in any order or by the file of their rook (`HAha`), read as those of the standard squares. The rest is read as [`Setup::from_fen_lenient`] reads it, and the position built as [`Position::from_setup`] builds it: one that contradicts its castling rights or its en passant square is refused, never repaired.
///
/// # Errors
///
/// [`FenError::Syntax`] when the text is not a FEN, an empty one included; [`FenError::Position`] when its setup is not a position.
///
/// ```
/// use edwards::read_fen_tag;
///
/// let position = read_fen_tag("4k3/8/8/8/8/8/8/R3K3_w_A")?;
/// assert_eq!(position.fen().to_string(), "4k3/8/8/8/8/8/8/R3K3 w Q - 0 1");
/// # Ok::<(), lucena::FenError>(())
/// ```
pub fn read_fen_tag(text: &str) -> Result<Position, FenError> {
    let mut fields: Vec<&str> = text
        .split(|character: char| character.is_ascii_whitespace() || character == '_')
        .filter(|field| !field.is_empty())
        .collect();
    let given = fields.len();
    if given == 0 {
        return Err(FenError::Syntax(FenSyntaxError::FieldCount));
    }
    fields.extend(["w", "-", "-"].iter().skip(given - 1));
    let castling = standard_castling(fields[2]);
    fields[2] = &castling;
    let setup = Setup::from_fen_lenient(&fields.join(" "))?;
    Ok(Position::from_setup(setup)?)
}

/// The castling field in the standard's order and letters, or as it is when it holds anything but the letters of the four rights and of their rooks' files.
fn standard_castling(field: &str) -> String {
    let rights: String = [('K', 'H'), ('Q', 'A'), ('k', 'h'), ('q', 'a')]
        .iter()
        .filter(|(letter, file)| field.contains([*letter, *file]))
        .map(|(letter, _)| letter)
        .collect();
    let known = field.chars().all(|letter| "KQkqHAha".contains(letter));
    if known { rights } else { field.to_string() }
}

#[cfg(test)]
mod tests {
    use super::read_fen_tag;
    use lucena::{FenError, FenSyntaxError, PositionError};

    const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR";
    const KINGS: &str = "4k3/8/8/8/8/8/8/4K3";

    fn read(text: &str) -> Result<String, FenError> {
        read_fen_tag(text).map(|position| position.fen().to_string())
    }

    #[test]
    fn missing_fields_take_their_defaults() {
        assert_eq!(read(KINGS), Ok(format!("{KINGS} w - - 0 1")));
        assert_eq!(read(&format!("{KINGS} b")), Ok(format!("{KINGS} b - - 0 1")));
        assert_eq!(read(&format!("{KINGS} w -")), Ok(format!("{KINGS} w - - 0 1")));
        assert_eq!(read(&format!("{KINGS} w - - 12")), Ok(format!("{KINGS} w - - 12 1")));
        assert_eq!(
            read(&format!("{KINGS} b - - 12 34")),
            Ok(format!("{KINGS} b - - 12 34"))
        );
    }

    #[test]
    fn castling_rights_are_read_in_any_order_or_by_the_file_of_their_rook() {
        for rights in ["KQkq", "QKqk", "kqKQ", "HAha", "ahAH", "KAhq"] {
            assert_eq!(
                read(&format!("{START} w {rights} - 0 1")),
                Ok(format!("{START} w KQkq - 0 1")),
                "{rights}"
            );
        }
        assert_eq!(
            read("4k3/8/8/8/8/8/8/R3K3 w A"),
            Ok("4k3/8/8/8/8/8/8/R3K3 w Q - 0 1".to_owned())
        );
    }

    #[test]
    fn fields_are_separated_by_blanks_or_underscores() {
        let expected = Ok(format!("{START} w KQkq - 0 1"));
        assert_eq!(read(&format!("{START}_w_KQkq_-_0_1")), expected);
        assert_eq!(read(&format!("  {START}\tw  KQkq\n- 0 1 ")), expected);
    }

    #[test]
    fn a_text_that_is_no_fen_is_a_syntax_error() {
        assert_eq!(read(""), Err(FenError::Syntax(FenSyntaxError::FieldCount)));
        assert_eq!(read(" _ "), Err(FenError::Syntax(FenSyntaxError::FieldCount)));
        assert!(matches!(read("not a position"), Err(FenError::Syntax(_))));
        assert!(matches!(
            read(&format!("{START} w KXkq - 0 1")),
            Err(FenError::Syntax(_))
        ));
        assert!(matches!(
            read(&format!("{START} w KQkq - 0 1 extra")),
            Err(FenError::Syntax(_))
        ));
        assert!(matches!(read(&"8/".repeat(4096)), Err(FenError::Syntax(_))));
    }

    #[test]
    fn a_setup_that_is_no_position_is_refused_never_repaired() {
        // Castling rights without a rook on its square, an en passant square without a pawn to take, a missing king.
        assert!(matches!(
            read(&format!("{KINGS} w KQkq - 0 1")),
            Err(FenError::Position(_))
        ));
        assert!(matches!(
            read(&format!("{START} w - e3 0 1")),
            Err(FenError::Position(_))
        ));
        assert_eq!(
            read("8/8/8/8/8/8/8/4K3 w - - 0 1"),
            Err(FenError::Position(PositionError::MissingKing(lucena::Color::Black)))
        );
    }
}
