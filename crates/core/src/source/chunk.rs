use memchr::memchr;

use super::scan::quotes;

pub const PARALLEL_THRESHOLD: usize = 4 << 20;

pub fn chunks(body: &str, parts: usize) -> Vec<&str> {
    if parts < 2 || body.len() < PARALLEL_THRESHOLD {
        return vec![body];
    }
    let target = body.len() / parts;
    let mut cuts = vec![0];
    let mut odd = false;
    let mut from = 0;
    while cuts.len() < parts {
        let goal = (cuts[cuts.len() - 1] + target).max(from);
        let Some(mut cut) = boundary(body, goal) else {
            break;
        };
        odd ^= quotes(&body[from..cut]) % 2 == 1;
        while odd {
            let Some(next) = boundary(body, cut) else {
                cut = body.len();
                break;
            };
            odd ^= quotes(&body[cut..next]) % 2 == 1;
            cut = next;
        }
        if cut >= body.len() {
            break;
        }
        cuts.push(cut);
        from = cut;
    }
    cuts.push(body.len());
    cuts.windows(2).map(|w| &body[w[0]..w[1]]).collect()
}

fn boundary(body: &str, from: usize) -> Option<usize> {
    memchr(b'\n', body.as_bytes().get(from..)?).map(|i| from + i + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(rows: usize) -> String {
        (0..rows)
            .map(|i| format!("{i},\"note {i}\nline two\",x\n"))
            .collect()
    }

    #[test]
    fn small_inputs_stay_in_one_chunk() {
        assert_eq!(chunks("a\nb\n", 8), vec!["a\nb\n"]);
    }

    #[test]
    fn cuts_on_line_ends_outside_quotes_and_keeps_every_byte() {
        let text = body(PARALLEL_THRESHOLD / 20);
        let parts = chunks(&text, 6);
        assert!(parts.len() > 1);
        assert_eq!(parts.concat(), text);
        assert!(parts
            .iter()
            .all(|p| quotes(p) % 2 == 0 && p.ends_with('\n')));
        assert!(parts
            .iter()
            .skip(1)
            .all(|p| p.as_bytes()[0].is_ascii_digit()));
    }
}
