//! Bounded arithmetic parsing; never evaluates commands or executable code.
const MAX_LEN: usize = 200;
const MAX_DEPTH: u32 = 64;
struct Parser<'a> {
    bytes: &'a [u8],
    i: usize,
}
impl Parser<'_> {
    fn whitespace(&mut self) {
        while self
            .bytes
            .get(self.i)
            .is_some_and(|b| b.is_ascii_whitespace())
        {
            self.i += 1
        }
    }
    fn expression(&mut self, depth: u32) -> Option<f64> {
        let mut v = self.term(depth)?;
        loop {
            self.whitespace();
            let op = *self.bytes.get(self.i).unwrap_or(&0);
            if op != b'+' && op != b'-' {
                break;
            }
            self.i += 1;
            let rhs = self.term(depth)?;
            v = if op == b'+' { v + rhs } else { v - rhs };
        }
        Some(v)
    }
    fn term(&mut self, depth: u32) -> Option<f64> {
        let mut v = self.primary(depth)?;
        loop {
            self.whitespace();
            let op = *self.bytes.get(self.i).unwrap_or(&0);
            if op != b'*' && op != b'/' {
                break;
            }
            self.i += 1;
            let rhs = self.primary(depth)?;
            v = if op == b'*' { v * rhs } else { v / rhs };
        }
        Some(v)
    }
    fn primary(&mut self, depth: u32) -> Option<f64> {
        if depth > MAX_DEPTH {
            return None;
        }
        self.whitespace();
        let first = *self.bytes.get(self.i)?;
        if first == b'+' || first == b'-' {
            self.i += 1;
            let v = self.primary(depth + 1)?;
            return Some(if first == b'-' { -v } else { v });
        }
        if first == b'(' {
            self.i += 1;
            let v = self.expression(depth + 1)?;
            self.whitespace();
            if self.bytes.get(self.i) != Some(&b')') {
                return None;
            }
            self.i += 1;
            return Some(v);
        }
        let start = self.i;
        let mut dot = false;
        let mut digit = false;
        while let Some(&c) = self.bytes.get(self.i) {
            if c.is_ascii_digit() {
                digit = true;
                self.i += 1
            } else if c == b'.' && !dot {
                dot = true;
                self.i += 1
            } else {
                break;
            }
        }
        if !digit {
            return None;
        }
        std::str::from_utf8(&self.bytes[start..self.i])
            .ok()?
            .parse()
            .ok()
    }
}
pub fn calculate(input: &str) -> Option<f64> {
    if input.trim().is_empty() || input.len() > MAX_LEN || !input.is_ascii() {
        return None;
    }
    let mut p = Parser {
        bytes: input.as_bytes(),
        i: 0,
    };
    let n = p.expression(0)?;
    p.whitespace();
    (p.i == p.bytes.len() && n.is_finite()).then_some(if n == 0.0 { 0.0 } else { n })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn honors_precedence_parentheses_and_unary() {
        assert_eq!(calculate(" 2+3*4 "), Some(14.0));
        assert_eq!(calculate("-(2+3)*.5"), Some(-2.5));
        assert_eq!(calculate("3/2"), Some(1.5));
    }
    #[test]
    fn rejects_commands_invalid_numbers_and_unbounded_input() {
        for value in ["1/0", "1+", "1..2", "2^8", "1;cmd.exe", ". ", "1e5"] {
            assert_eq!(calculate(value), None)
        }
        assert_eq!(calculate(&"(".repeat(70)), None);
        assert_eq!(calculate(&"1".repeat(201)), None);
    }
}
