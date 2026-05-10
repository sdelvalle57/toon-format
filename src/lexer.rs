use crate::error::{Error, Result};

/// A token in the TOON format
#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    /// An unquoted identifier or key (e.g., `users`, `id`)
    Ident(String),
    /// A quoted string
    String(String),
    /// A number (integer or float)
    Number(String),
    /// Boolean true
    True,
    /// Boolean false
    False,
    /// Null literal
    Null,
    /// Colon (:)
    Colon,
    /// Open bracket ([)
    OpenBracket,
    /// Close bracket (])
    CloseBracket,
    /// Open brace ({)
    OpenBrace,
    /// Close brace (})
    CloseBrace,
    /// Comma (,)
    Comma,
    /// Pipe (|)
    Pipe,
    /// Hyphen (-) for list items
    Hyphen,
    /// Indentation (spaces at start of line)
    Indent(usize),
    /// Newline
    Newline,
    /// End of file
    Eof,
}

/// Lexer for TOON format
pub struct Lexer<'a> {
    input: &'a str,
    pos: usize,
    line: usize,
    col: usize,
}

impl<'a> Lexer<'a> {
    /// Creates a new lexer from input string
    pub fn new(input: &'a str) -> Self {
        Lexer {
            input,
            pos: 0,
            line: 1,
            col: 1,
        }
    }

    /// Returns the current byte position
    pub fn pos(&self) -> usize {
        self.pos
    }

    /// Returns the current line number
    pub fn line(&self) -> usize {
        self.line
    }

    /// Returns the current column number
    pub fn col(&self) -> usize {
        self.col
    }

    /// Returns the next character without consuming it
    fn peek(&self) -> Option<char> {
        self.input[self.pos..].chars().next()
    }

    /// Returns the next nth character without consuming it
    fn peek_nth(&self, n: usize) -> Option<char> {
        self.input[self.pos..].chars().nth(n)
    }

    /// Consumes and returns the next character
    fn next_char(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += ch.len_utf8();
        if ch == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(ch)
    }

    /// Checks if the current position is at the start of a line
    fn is_line_start(&self) -> bool {
        self.pos == 0 || self.input[..self.pos].ends_with('\n')
    }

    /// Skips whitespace (spaces and tabs) but NOT newlines
    fn skip_whitespace_inline(&mut self) {
        while let Some(ch) = self.peek() {
            if ch == ' ' || ch == '\t' {
                self.next_char();
            } else {
                break;
            }
        }
    }

    /// Lexes the input and returns all tokens
    pub fn lex(&mut self) -> Result<Vec<Token>> {
        let mut tokens = Vec::new();

        while self.pos < self.input.len() {
            // Handle indentation at line start
            if self.is_line_start() {
                let indent = self.count_indentation();
                if indent > 0 {
                    tokens.push(Token::Indent(indent));
                }
            }

            let ch = match self.peek() {
                Some(c) => c,
                None => break,
            };

            match ch {
                ' ' | '\t' => {
                    // Skip inline whitespace (not at line start)
                    self.skip_whitespace_inline();
                }
                '\n' | '\r' => {
                    self.next_char();
                    if ch == '\r' && self.peek() == Some('\n') {
                        self.next_char();
                    }
                    tokens.push(Token::Newline);
                }
                ':' => {
                    self.next_char();
                    tokens.push(Token::Colon);
                }
                '[' => {
                    self.next_char();
                    tokens.push(Token::OpenBracket);
                }
                ']' => {
                    self.next_char();
                    tokens.push(Token::CloseBracket);
                }
                '{' => {
                    self.next_char();
                    tokens.push(Token::OpenBrace);
                }
                '}' => {
                    self.next_char();
                    tokens.push(Token::CloseBrace);
                }
                ',' => {
                    self.next_char();
                    tokens.push(Token::Comma);
                }
                '|' => {
                    self.next_char();
                    tokens.push(Token::Pipe);
                }
                '-' => {
                    // Could be list item or negative number
                    if self.peek_nth(1).map_or(false, |c| c.is_ascii_digit()) {
                        tokens.push(self.lex_number()?);
                    } else {
                        self.next_char();
                        tokens.push(Token::Hyphen);
                    }
                }
                '"' | '\'' => {
                    tokens.push(self.lex_string()?);
                }
                '0'..='9' => {
                    tokens.push(self.lex_number()?);
                }
                '#' => {
                    // Skip comments (TOON spec doesn't allow comments,
                    // but we can skip them gracefully)
                    self.skip_comment();
                }
                _ => {
                    if ch.is_alphabetic() || ch == '_' {
                        tokens.push(self.lex_identifier_or_keyword()?);
                    } else {
                        return Err(Error::InvalidCharacter {
                            ch,
                            pos: self.pos,
                        });
                    }
                }
            }
        }

        tokens.push(Token::Eof);
        Ok(tokens)
    }

    /// Counts leading spaces at current position
    fn count_indentation(&mut self) -> usize {
        let mut count = 0;
        while let Some(ch) = self.peek() {
            if ch == ' ' {
                count += 1;
                self.next_char();
            } else if ch == '\t' {
                // TOON spec says tabs MUST NOT be used for indentation
                // But we can be lenient and count them as spaces
                count += 1;
                self.next_char();
            } else {
                break;
            }
        }
        count
    }

    /// Skips a comment line
    fn skip_comment(&mut self) {
        while let Some(ch) = self.next_char() {
            if ch == '\n' {
                break;
            }
        }
    }

    /// Lexes a string literal
    fn lex_string(&mut self) -> Result<Token> {
        let quote = self.next_char().unwrap();
        let mut result = String::new();

        loop {
            match self.next_char() {
                Some(ch) if ch == quote => {
                    return Ok(Token::String(result));
                }
                Some('\\') => {
                    match self.next_char() {
                        Some('n') => result.push('\n'),
                        Some('r') => result.push('\r'),
                        Some('t') => result.push('\t'),
                        Some('\\') => result.push('\\'),
                        Some('"') => result.push('"'),
                        Some('\'') => result.push('\''),
                        Some(ch) => {
                            return Err(Error::InvalidEscape {
                                seq: format!("\\{}", ch),
                                pos: self.pos,
                            });
                        }
                        None => return Err(Error::UnexpectedEof),
                    }
                }
                Some(ch) => result.push(ch),
                None => return Err(Error::UnexpectedEof),
            }
        }
    }

    /// Lexes a number
    fn lex_number(&mut self) -> Result<Token> {
        let start = self.pos;
        let mut has_dot = false;
        let mut has_exp = false;

        // Handle negative sign
        if self.peek() == Some('-') {
            self.next_char();
        }

        while let Some(ch) = self.peek() {
            match ch {
                '0'..='9' => {
                    self.next_char();
                }
                '.' if !has_dot && !has_exp => {
                    has_dot = true;
                    self.next_char();
                }
                'e' | 'E' if !has_exp => {
                    has_exp = true;
                    self.next_char();
                    // Handle exponent sign
                    if let Some('+') | Some('-') = self.peek() {
                        self.next_char();
                    }
                }
                _ => break,
            }
        }

        let text = &self.input[start..self.pos];
        if text.is_empty() || text == "-" {
            return Err(Error::InvalidNumber {
                text: text.to_string(),
                pos: start,
            });
        }

        Ok(Token::Number(text.to_string()))
    }

    /// Lexes an identifier or keyword (true, false, null)
    fn lex_identifier_or_keyword(&mut self) -> Result<Token> {
        let start = self.pos;

        while let Some(ch) = self.peek() {
            if ch.is_alphanumeric() || ch == '_' || ch == '.' {
                self.next_char();
            } else {
                break;
            }
        }

        let text = &self.input[start..self.pos];

        match text {
            "true" => Ok(Token::True),
            "false" => Ok(Token::False),
            "null" => Ok(Token::Null),
            _ => Ok(Token::Ident(text.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lex_simple_object() {
        let input = "id: 123\nname: Alice";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.lex().unwrap();

        assert_eq!(
            tokens,
            vec![
                Token::Ident("id".to_string()),
                Token::Colon,
                Token::Number("123".to_string()),
                Token::Newline,
                Token::Ident("name".to_string()),
                Token::Colon,
                Token::Ident("Alice".to_string()),
                Token::Eof,
            ]
        );
    }

    #[test]
    fn test_lex_quoted_string() {
        let input = "name: \"Alice Smith\"";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.lex().unwrap();

        assert_eq!(
            tokens,
            vec![
                Token::Ident("name".to_string()),
                Token::Colon,
                Token::String("Alice Smith".to_string()),
                Token::Eof,
            ]
        );
    }

    #[test]
    fn test_lex_array_header() {
        let input = "users[3]{id,name}:";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.lex().unwrap();

        assert_eq!(
            tokens,
            vec![
                Token::Ident("users".to_string()),
                Token::OpenBracket,
                Token::Number("3".to_string()),
                Token::CloseBracket,
                Token::OpenBrace,
                Token::Ident("id".to_string()),
                Token::Comma,
                Token::Ident("name".to_string()),
                Token::CloseBrace,
                Token::Colon,
                Token::Eof,
            ]
        );
    }

    #[test]
    fn test_lex_boolean_and_null() {
        let input = "active: true\ncount: null";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.lex().unwrap();

        assert_eq!(
            tokens,
            vec![
                Token::Ident("active".to_string()),
                Token::Colon,
                Token::True,
                Token::Newline,
                Token::Ident("count".to_string()),
                Token::Colon,
                Token::Null,
                Token::Eof,
            ]
        );
    }

    #[test]
    fn test_lex_indentation() {
        let input = "user:\n  id: 1\n  name: Alice";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.lex().unwrap();

        assert_eq!(
            tokens,
            vec![
                Token::Ident("user".to_string()),
                Token::Colon,
                Token::Newline,
                Token::Indent(2),
                Token::Ident("id".to_string()),
                Token::Colon,
                Token::Number("1".to_string()),
                Token::Newline,
                Token::Indent(2),
                Token::Ident("name".to_string()),
                Token::Colon,
                Token::Ident("Alice".to_string()),
                Token::Eof,
            ]
        );
    }

    #[test]
    fn test_lex_list_item() {
        let input = "- first\n- second";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.lex().unwrap();

        assert_eq!(
            tokens,
            vec![
                Token::Hyphen,
                Token::Ident("first".to_string()),
                Token::Newline,
                Token::Hyphen,
                Token::Ident("second".to_string()),
                Token::Eof,
            ]
        );
    }

    #[test]
    fn test_lex_pipe_delimiter() {
        let input = "1|Alice|admin";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.lex().unwrap();

        assert_eq!(
            tokens,
            vec![
                Token::Number("1".to_string()),
                Token::Pipe,
                Token::Ident("Alice".to_string()),
                Token::Pipe,
                Token::Ident("admin".to_string()),
                Token::Eof,
            ]
        );
    }

    #[test]
    fn test_lex_negative_number() {
        let input = "value: -42";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.lex().unwrap();

        assert_eq!(
            tokens,
            vec![
                Token::Ident("value".to_string()),
                Token::Colon,
                Token::Number("-42".to_string()),
                Token::Eof,
            ]
        );
    }

    #[test]
    fn test_lex_float() {
        let input = "value: 3.14";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.lex().unwrap();

        assert_eq!(
            tokens,
            vec![
                Token::Ident("value".to_string()),
                Token::Colon,
                Token::Number("3.14".to_string()),
                Token::Eof,
            ]
        );
    }
}
