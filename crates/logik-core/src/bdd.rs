//! Binäre Entscheidungsdiagramme: Zwei Schaltungen sind genau dann gleich, wenn ihr Diagramm dasselbe ist.

use std::collections::HashMap;

pub type Bdd = u32;
pub const FALSE: Bdd = 0;
pub const TRUE: Bdd = 1;

/// Ab hier wird der Beweis aufgegeben, damit er nie lange dauert.
const MAX_NODES: usize = 150_000;

/// Das Diagramm wird zu groß, zum Beispiel beim Malnehmen.
#[derive(Clone, Copy, Debug)]
pub struct TooBig;

type Res = Result<Bdd, TooBig>;

pub struct Manager {
    /// Variable, Zweig für 0, Zweig für 1.
    nodes: Vec<(u32, Bdd, Bdd)>,
    unique: HashMap<(u32, Bdd, Bdd), Bdd>,
    cache: HashMap<(Bdd, Bdd, Bdd), Bdd>,
}

impl Default for Manager {
    fn default() -> Self {
        let end = (u32::MAX, 0, 0);
        Self { nodes: vec![end, end], unique: HashMap::new(), cache: HashMap::new() }
    }
}

impl Manager {
    pub fn var(&mut self, index: u32) -> Res {
        self.make(index, FALSE, TRUE)
    }

    fn make(&mut self, var: u32, low: Bdd, high: Bdd) -> Res {
        if low == high {
            return Ok(low);
        }
        if let Some(id) = self.unique.get(&(var, low, high)) {
            return Ok(*id);
        }
        if self.nodes.len() >= MAX_NODES {
            return Err(TooBig);
        }
        let id = self.nodes.len() as Bdd;
        self.nodes.push((var, low, high));
        self.unique.insert((var, low, high), id);
        Ok(id)
    }

    /// Wenn `cond`, dann `yes`, sonst `no`.
    pub fn ite(&mut self, cond: Bdd, yes: Bdd, no: Bdd) -> Res {
        match (cond, yes, no) {
            (TRUE, _, _) => return Ok(yes),
            (FALSE, _, _) => return Ok(no),
            (_, TRUE, FALSE) => return Ok(cond),
            _ if yes == no => return Ok(yes),
            _ => {}
        }
        if let Some(id) = self.cache.get(&(cond, yes, no)) {
            return Ok(*id);
        }
        let top = [cond, yes, no].iter().map(|n| self.nodes[*n as usize].0).min().unwrap_or(u32::MAX);
        let branch = |nodes: &[(u32, Bdd, Bdd)], id: Bdd, high: bool| match nodes[id as usize] {
            (var, lo, hi) if var == top => {
                if high {
                    hi
                } else {
                    lo
                }
            }
            _ => id,
        };
        let [low, high] = [false, true].map(|high| {
            (branch(&self.nodes, cond, high), branch(&self.nodes, yes, high), branch(&self.nodes, no, high))
        });
        let low = self.ite(low.0, low.1, low.2)?;
        let high = self.ite(high.0, high.1, high.2)?;
        let id = self.make(top, low, high)?;
        self.cache.insert((cond, yes, no), id);
        Ok(id)
    }

    pub fn not(&mut self, a: Bdd) -> Res {
        self.ite(a, FALSE, TRUE)
    }

    pub fn and(&mut self, a: Bdd, b: Bdd) -> Res {
        self.ite(a, b, FALSE)
    }

    pub fn or(&mut self, a: Bdd, b: Bdd) -> Res {
        self.ite(a, TRUE, b)
    }

    pub fn xor(&mut self, a: Bdd, b: Bdd) -> Res {
        let not_b = self.not(b)?;
        self.ite(a, not_b, b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gleiche_funktionen_haben_dasselbe_diagramm() -> Result<(), TooBig> {
        let mut m = Manager::default();
        let (a, b) = (m.var(0)?, m.var(1)?);
        let direct = m.xor(a, b)?;
        // Aus vier NAND-Gattern
        let mut nand = |x, y| m.and(x, y).and_then(|v| m.not(v));
        let n = nand(a, b)?;
        let (left, right) = (nand(a, n)?, nand(b, n)?);
        assert_eq!(nand(left, right)?, direct);
        Ok(())
    }
}
