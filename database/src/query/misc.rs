use sqlx::{AssertSqlSafe, Error, Pool, Postgres};

fn split_statements(sql: &str) -> Vec<&str> {
    let bytes = sql.as_bytes();
    let len = bytes.len();
    let mut statements: Vec<&str> = Vec::new();
    let mut i = 0;
    let mut start = 0;

    while i < len {
        match bytes[i] {
            // Dollar-quote: $tag$...$tag$. Only a valid opener (empty or identifier tag, not starting with a digit) starts one,
            // a lone '$' or a parameter like $1 is plain SQL
            // A '$' inside an identifier (like a$b) is part of the identifier
            b'$' if i > 0 && (is_ident_byte(bytes[i - 1]) || bytes[i - 1] == b'$') => {
                i += 1;
            }
            b'$' => {
                let mut tag_end = i + 1;
                while tag_end < len && is_ident_byte(bytes[tag_end]) {
                    tag_end += 1;
                }
                if tag_end < len && bytes[tag_end] == b'$' && (tag_end == i + 1 || !bytes[i + 1].is_ascii_digit()) {
                    let tag = &bytes[i..=tag_end];
                    let body_start = tag_end + 1;
                    i = match bytes[body_start..].windows(tag.len()).position(|window| window == tag) {
                        Some(close) => body_start + close + tag.len(),
                        None => len,
                    };
                } else {
                    i += 1;
                }
            }
            // Single-quoted string
            b'\'' => {
                i += 1;
                while i < len {
                    if bytes[i] == b'\'' {
                        i += 1;
                        if i < len && bytes[i] == b'\'' {
                            i += 1; // escaped ''
                        } else {
                            break;
                        }
                    } else {
                        i += 1;
                    }
                }
            }
            // Line comment
            b'-' if i + 1 < len && bytes[i + 1] == b'-' => {
                while i < len && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            // Block comment, Postgres nests them
            b'/' if i + 1 < len && bytes[i + 1] == b'*' => {
                i += 2;
                let mut depth = 1;
                while depth > 0 && i + 1 < len {
                    if bytes[i] == b'/' && bytes[i + 1] == b'*' {
                        depth += 1;
                        i += 2;
                    } else if bytes[i] == b'*' && bytes[i + 1] == b'/' {
                        depth -= 1;
                        i += 2;
                    } else {
                        i += 1;
                    }
                }
                if depth > 0 {
                    i = len;
                }
            }
            // Statement terminator
            b';' => {
                let stmt = sql[start..i].trim();
                if !stmt.is_empty() {
                    statements.push(stmt);
                }
                i += 1;
                start = i;
            }
            _ => {
                i += 1;
            }
        }
    }
    let tail = sql[start..].trim();
    if !tail.is_empty() {
        statements.push(tail);
    }
    statements
}

fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80
}

pub async fn execute_ddl(ddl: &str, pool: &Pool<Postgres>) -> Result<(), Error> {
    let mut conn = pool.acquire().await?;
    for statement in split_statements(ddl) {
        sqlx::raw_sql(AssertSqlSafe(statement)).execute(&mut *conn).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::split_statements;

    #[test]
    fn splits_on_semicolons() {
        assert_eq!(split_statements("CREATE TABLE a (x INT); DROP TABLE b;"), vec!["CREATE TABLE a (x INT)", "DROP TABLE b"]);
    }

    #[test]
    fn keeps_dollar_quoted_bodies() {
        let sql = "DO $$ BEGIN PERFORM 1; END $$; CREATE FUNCTION f() RETURNS INT AS $body$ SELECT 1; $body$ LANGUAGE sql;";
        assert_eq!(
            split_statements(sql),
            vec!["DO $$ BEGIN PERFORM 1; END $$", "CREATE FUNCTION f() RETURNS INT AS $body$ SELECT 1; $body$ LANGUAGE sql"]
        );
    }

    #[test]
    fn lone_dollar_and_parameters_are_plain_sql() {
        assert_eq!(split_statements("SELECT 'a' || $1; SELECT 2;"), vec!["SELECT 'a' || $1", "SELECT 2"]);
        assert_eq!(split_statements("SELECT $1$; SELECT 2;"), vec!["SELECT $1$", "SELECT 2"]);
        assert_eq!(split_statements("SELECT price$; SELECT 2;"), vec!["SELECT price$", "SELECT 2"]);
        assert_eq!(split_statements("SELECT a$b$c; SELECT 2;"), vec!["SELECT a$b$c", "SELECT 2"]);
        assert_eq!(split_statements("DO $é$ x; $é$; SELECT 2;"), vec!["DO $é$ x; $é$", "SELECT 2"]);
    }

    #[test]
    fn skips_quotes_and_comments() {
        let sql = "SELECT 'a;b'; -- c;d\nSELECT 2; /* e; /* f; */ g; */ SELECT 3;";
        assert_eq!(split_statements(sql), vec!["SELECT 'a;b'", "-- c;d\nSELECT 2", "/* e; /* f; */ g; */ SELECT 3"]);
    }
}
