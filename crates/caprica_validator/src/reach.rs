//! Reference state engine and the Tier-1 reachability proof.
//!
//! The proof explores the exact state space `(node, stats, clues)` using only
//! tier-1 choices, so it shows what a player can do with no model at all.
//! Dice checks branch into every outcome the current stat makes possible.

use crate::model::{Check, Choice, Cmp, Cond, Effect, NodeKind, Package, Rule, Start};
use crate::{limits, Report};
use std::collections::{BTreeSet, HashMap, VecDeque};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct State {
    pub node: usize,
    pub stats: Vec<i64>,
    pub clues: u64,
}

/// Outcome of taking one choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Goto,
    Pass,
    Fail,
}

#[derive(Debug, Clone)]
pub struct StartProof {
    pub start: String,
    pub ending: String,
    /// Shortest tier-1 play-through, as `node/choice` steps.
    pub witness: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Proof {
    pub states_explored: usize,
    pub starts: Vec<StartProof>,
    pub endings_reachable: Vec<String>,
}

pub struct Engine<'a> {
    pkg: &'a Package,
    node_ids: Vec<&'a str>,
    node_ix: HashMap<&'a str, usize>,
    stat_ids: Vec<&'a str>,
    stat_ix: HashMap<&'a str, usize>,
    clue_ix: HashMap<&'a str, u32>,
}

impl<'a> Engine<'a> {
    /// The package must already have passed reference checks.
    pub fn new(pkg: &'a Package) -> Self {
        let node_ids: Vec<&str> = pkg.nodes.keys().map(String::as_str).collect();
        let stat_ids: Vec<&str> = pkg.stats.keys().map(String::as_str).collect();
        Engine {
            pkg,
            node_ix: node_ids.iter().enumerate().map(|(i, k)| (*k, i)).collect(),
            node_ids,
            stat_ix: stat_ids.iter().enumerate().map(|(i, k)| (*k, i)).collect(),
            stat_ids,
            clue_ix: pkg
                .clues
                .keys()
                .enumerate()
                .map(|(i, k)| (k.as_str(), i as u32))
                .collect(),
        }
    }

    pub fn node_id(&self, state: &State) -> &'a str {
        self.node_ids[state.node]
    }

    fn kind(&self, node: usize) -> NodeKind {
        self.pkg.nodes[self.node_ids[node]].kind
    }

    pub fn is_ending(&self, state: &State) -> bool {
        self.kind(state.node) == NodeKind::Ending
    }

    fn clue_bit(&self, id: &str) -> u64 {
        self.clue_ix.get(id).map_or(0, |i| 1u64 << i)
    }

    fn clamp(&self, stat: usize, value: i64) -> i64 {
        let def = &self.pkg.stats[self.stat_ids[stat]];
        value.clamp(def.min, def.max)
    }

    pub fn start_state(&self, start: &Start) -> State {
        let mut stats: Vec<i64> = self.stat_ids.iter().map(|k| self.pkg.stats[*k].initial).collect();
        for (key, value) in &start.stats {
            if let Some(&i) = self.stat_ix.get(key.as_str()) {
                stats[i] = self.clamp(i, *value);
            }
        }
        let clues = start.clues.iter().fold(0, |acc, c| acc | self.clue_bit(c));
        State {
            node: self.node_ix.get(start.node.as_str()).copied().unwrap_or(0),
            stats,
            clues,
        }
    }

    /// Evaluates a condition. `fuel` bounds the number of visited AST nodes;
    /// an exhausted budget evaluates to `false`.
    pub fn eval(&self, cond: &Cond, state: &State, fuel: &mut u32) -> bool {
        if *fuel == 0 {
            return false;
        }
        *fuel -= 1;
        match cond {
            Cond::Always => true,
            Cond::All { of } => of.iter().all(|c| self.eval(c, state, fuel)),
            Cond::Any { of } => of.iter().any(|c| self.eval(c, state, fuel)),
            Cond::Not { of } => !self.eval(of, state, fuel),
            Cond::HasClue { id } => state.clues & self.clue_bit(id) != 0,
            Cond::Stat { key, cmp, value } => {
                let Some(&i) = self.stat_ix.get(key.as_str()) else {
                    return false;
                };
                let have = state.stats[i];
                match cmp {
                    Cmp::Lt => have < *value,
                    Cmp::Le => have <= *value,
                    Cmp::Eq => have == *value,
                    Cmp::Ne => have != *value,
                    Cmp::Ge => have >= *value,
                    Cmp::Gt => have > *value,
                }
            }
        }
    }

    fn holds(&self, cond: &Cond, state: &State) -> bool {
        let mut fuel = limits::EVAL_FUEL;
        self.eval(cond, state, &mut fuel)
    }

    /// The id of the gate rule that blocks `choice` in `state`, if any.
    pub fn blocking_rule(&self, choice: &Choice, state: &State) -> Option<&'a str> {
        self.pkg.rules.iter().find_map(|rule| match rule {
            Rule::Gate { id, blocks_tag, unless, .. }
                if choice.tags.contains(blocks_tag) && !self.holds(unless, state) =>
            {
                Some(id.as_str())
            }
            _ => None,
        })
    }

    /// Whether a player with no model can take `choice` in `state`.
    pub fn available(&self, choice: &Choice, state: &State) -> bool {
        choice.tier == 1
            && choice.requires.as_ref().is_none_or(|c| self.holds(c, state))
            && self.blocking_rule(choice, state).is_none()
    }

    fn apply_effects(&self, effects: &[Effect], state: &mut State) {
        for effect in effects {
            match effect {
                Effect::Add { stat, value } => {
                    if let Some(&i) = self.stat_ix.get(stat.as_str()) {
                        state.stats[i] = self.clamp(i, state.stats[i].saturating_add(*value));
                    }
                }
                Effect::Set { stat, value } => {
                    if let Some(&i) = self.stat_ix.get(stat.as_str()) {
                        state.stats[i] = self.clamp(i, *value);
                    }
                }
                Effect::Grant { clue } => state.clues |= self.clue_bit(clue),
                Effect::Revoke { clue } => state.clues &= !self.clue_bit(clue),
            }
        }
    }

    /// Moves to `target`, then lets the first matching redirect rule fire once.
    fn arrive(&self, mut state: State, target: &str) -> State {
        state.node = self.node_ix.get(target).copied().unwrap_or(state.node);
        if self.kind(state.node) == NodeKind::Ending {
            return state;
        }
        for rule in &self.pkg.rules {
            if let Rule::Redirect { when, goto, .. } = rule {
                if goto != target && self.holds(when, &state) {
                    if let Some(&i) = self.node_ix.get(goto.as_str()) {
                        state.node = i;
                    }
                    break;
                }
            }
        }
        state
    }

    /// Every state a tier-1 player can be in after one choice from `state`.
    pub fn successors(&self, state: &State) -> Vec<(usize, Outcome, State)> {
        let node = &self.pkg.nodes[self.node_ids[state.node]];
        let mut out = Vec::new();
        for (ci, choice) in node.choices.iter().enumerate() {
            if !self.available(choice, state) {
                continue;
            }
            let mut after = state.clone();
            self.apply_effects(&choice.effects, &mut after);
            match (&choice.goto, &choice.check) {
                (Some(target), None) => out.push((ci, Outcome::Goto, self.arrive(after, target))),
                (None, Some(Check::Ox { clues, pass, fail })) => {
                    let held = clues.iter().all(|c| after.clues & self.clue_bit(c) != 0);
                    let (outcome, target) = if held { (Outcome::Pass, pass) } else { (Outcome::Fail, fail) };
                    out.push((ci, outcome, self.arrive(after, target)));
                }
                (None, Some(Check::Dice { count, sides, stat, dc, pass, fail })) => {
                    let bonus = stat
                        .as_ref()
                        .and_then(|s| self.stat_ix.get(s.as_str()))
                        .map_or(0, |&i| after.stats[i]);
                    let lowest = i64::from(*count) + bonus;
                    let highest = i64::from(*count) * i64::from(*sides) + bonus;
                    if highest >= *dc {
                        out.push((ci, Outcome::Pass, self.arrive(after.clone(), pass)));
                    }
                    if lowest < *dc {
                        out.push((ci, Outcome::Fail, self.arrive(after, fail)));
                    }
                }
                _ => {}
            }
        }
        out
    }
}

fn step_label(eng: &Engine, pkg: &Package, from: &State, choice: usize, outcome: Outcome) -> String {
    let node = eng.node_id(from);
    let choice_id = &pkg.nodes[node].choices[choice].id;
    match outcome {
        Outcome::Goto => format!("{node}/{choice_id}"),
        Outcome::Pass => format!("{node}/{choice_id}:pass"),
        Outcome::Fail => format!("{node}/{choice_id}:fail"),
    }
}

/// Runs the proof and records errors, warnings and the witness paths.
pub fn prove(pkg: &Package, report: &mut Report) {
    let eng = Engine::new(pkg);
    let mut index: HashMap<State, usize> = HashMap::new();
    let mut states: Vec<State> = Vec::new();
    let mut edges: Vec<Vec<(usize, usize, Outcome)>> = Vec::new();
    let mut queue: VecDeque<usize> = VecDeque::new();
    let mut start_ix: Vec<usize> = Vec::new();

    let mut intern = |state: State,
                      states: &mut Vec<State>,
                      edges: &mut Vec<Vec<(usize, usize, Outcome)>>,
                      queue: &mut VecDeque<usize>| {
        if let Some(&i) = index.get(&state) {
            return i;
        }
        let i = states.len();
        index.insert(state.clone(), i);
        states.push(state);
        edges.push(Vec::new());
        queue.push_back(i);
        i
    };

    for start in &pkg.starts {
        let s = eng.start_state(start);
        start_ix.push(intern(s, &mut states, &mut edges, &mut queue));
    }

    while let Some(i) = queue.pop_front() {
        let state = states[i].clone();
        if eng.is_ending(&state) {
            continue;
        }
        for (choice, outcome, next) in eng.successors(&state) {
            if states.len() >= limits::MAX_REACH_STATES {
                report.err(
                    "E_REACH_FUEL",
                    "/nodes",
                    format!(
                        "state space exceeds {} states; the Tier-1 proof cannot be completed",
                        limits::MAX_REACH_STATES
                    ),
                );
                return;
            }
            let j = intern(next, &mut states, &mut edges, &mut queue);
            edges[i].push((j, choice, outcome));
        }
    }

    // Backward closure: which states can still reach an ending?
    let mut reverse: Vec<Vec<usize>> = vec![Vec::new(); states.len()];
    for (i, outs) in edges.iter().enumerate() {
        for (j, _, _) in outs {
            reverse[*j].push(i);
        }
    }
    let mut can_end = vec![false; states.len()];
    let mut back: VecDeque<usize> = VecDeque::new();
    for (i, state) in states.iter().enumerate() {
        if eng.is_ending(state) {
            can_end[i] = true;
            back.push_back(i);
        }
    }
    while let Some(j) = back.pop_front() {
        for &i in &reverse[j] {
            if !can_end[i] {
                can_end[i] = true;
                back.push_back(i);
            }
        }
    }

    let mut proof = Proof { states_explored: states.len(), ..Proof::default() };

    for (n, start) in pkg.starts.iter().enumerate() {
        let s = start_ix[n];
        if !can_end[s] {
            report.err(
                "E_NO_REACHABLE_ENDING",
                format!("/starts/{n}"),
                format!(
                    "starting set `{}` cannot reach any ending with tier-1 choices alone",
                    start.id
                ),
            );
            continue;
        }
        // Shortest witness by breadth-first search over the explored graph.
        let mut parent: HashMap<usize, (usize, usize, Outcome)> = HashMap::new();
        let mut seen = vec![false; states.len()];
        let mut bfs = VecDeque::from([s]);
        seen[s] = true;
        let mut goal = None;
        while let Some(i) = bfs.pop_front() {
            if eng.is_ending(&states[i]) {
                goal = Some(i);
                break;
            }
            for &(j, choice, outcome) in &edges[i] {
                if !seen[j] {
                    seen[j] = true;
                    parent.insert(j, (i, choice, outcome));
                    bfs.push_back(j);
                }
            }
        }
        if let Some(goal) = goal {
            let mut witness = Vec::new();
            let mut at = goal;
            while let Some(&(from, choice, outcome)) = parent.get(&at) {
                witness.push(step_label(&eng, pkg, &states[from], choice, outcome));
                at = from;
            }
            witness.reverse();
            proof.starts.push(StartProof {
                start: start.id.clone(),
                ending: eng.node_id(&states[goal]).to_string(),
                witness,
            });
        }
    }

    let soft: BTreeSet<&str> = states
        .iter()
        .enumerate()
        .filter(|(i, _)| !can_end[*i])
        .map(|(_, s)| eng.node_id(s))
        .collect();
    for node in soft.iter().take(10) {
        report.err(
            "E_SOFTLOCK",
            format!("/nodes/{node}"),
            format!("a tier-1 player can arrive at `{node}` in a state from which no ending is reachable"),
        );
    }

    let reached: BTreeSet<&str> = states.iter().map(|s| eng.node_id(s)).collect();
    for (id, node) in &pkg.nodes {
        if reached.contains(id.as_str()) {
            if node.kind == NodeKind::Ending {
                proof.endings_reachable.push(id.clone());
            }
            continue;
        }
        match node.kind {
            NodeKind::Ending => report.err(
                "E_DEAD_ENDING",
                format!("/nodes/{id}"),
                format!("ending `{id}` can never be reached with tier-1 choices"),
            ),
            NodeKind::Cut => report.warn(
                "W_ORPHAN_NODE",
                format!("/nodes/{id}"),
                format!("cut `{id}` can never be reached with tier-1 choices"),
            ),
        }
    }

    report.proof = Some(proof);
}
