//! Asking a person at the terminal for a secret that nothing else supplies,
//! and whether to save it. [`Ask`] is the seam, so the tests answer
//! through a fake and need no terminal.

use std::io::{self, IsTerminal as _};

use crumbkit::{Run, Yes};
use starmap::{Name, Secret};
use zeroize::Zeroizing;

/// A person who can be asked for a secret.
pub(crate) trait Ask {
    /// Whether a person can answer: the caller did not pass `--no-input`,
    /// standard input and standard error are terminals, and no coding agent
    /// runs starmap.
    fn can_ask(&self) -> bool;

    /// Asks for the value of the secret `name` with hidden input. It
    /// returns `None` when the person typed nothing or the answer cannot
    /// be read.
    fn secret(&mut self, name: &Name) -> Option<Secret>;

    /// Asks `question`, and returns whether the person answered yes.
    fn save(&mut self, question: &str) -> bool;
}

/// The person at the terminal of the process that runs starmap.
#[derive(Debug)]
pub(crate) struct Terminal<'a> {
    /// The run's output, which asks the yes-or-no question as crumbkit
    /// asks every question.
    output: &'a mut Run,
    /// Whether a person can answer.
    interactive: bool,
}

impl<'a> Terminal<'a> {
    /// Returns the person at the terminal, who can answer when
    /// `interactive` is true.
    pub(crate) fn new(output: &'a mut Run, interactive: bool) -> Self {
        Self {
            output,
            interactive,
        }
    }
}

impl Ask for Terminal<'_> {
    fn can_ask(&self) -> bool {
        self.interactive
    }

    /// rpassword writes the prompt to the terminal and reads the answer
    /// from it with echo turned off, so the value never shows on screen.
    fn secret(&mut self, name: &Name) -> Option<Secret> {
        let prompt = format!("{name} has no bind and no saved value. Type it (input is hidden): ");
        let mut typed = Zeroizing::new(rpassword::prompt_password(prompt).ok()?);
        if typed.is_empty() {
            return None;
        }
        Some(Secret::new(std::mem::take(&mut *typed)))
    }

    /// crumbkit asks the question on standard error and reads the answer
    /// from standard input, and any answer but yes declines.
    fn save(&mut self, question: &str) -> bool {
        self.output.confirm(Yes::default(), question).is_ok()
    }
}

/// Reports whether a person can answer a question: the caller did not pass
/// `--no-input` (`no_input` is false), standard input and standard error are
/// both terminals, and `crumbkit::agent::detect` finds no coding agent. It
/// is the rule crumbkit uses before it asks the save question (ADR-0043), so
/// starmap never asks for a secret and then has its save question refused.
pub(crate) fn person_can_answer(no_input: bool) -> bool {
    can_answer(no_input, terminals, || crumbkit::agent::detect().is_some())
}

/// Decides as [`person_can_answer`] does, with `terminals` reporting
/// whether both streams are terminals and `agent` whether a coding agent
/// runs starmap. Each check runs only when the ones before it leave the
/// answer open, so no agent is detected for a run that cannot ask anyway.
fn can_answer(
    no_input: bool,
    terminals: impl FnOnce() -> bool,
    agent: impl FnOnce() -> bool,
) -> bool {
    !no_input && terminals() && !agent()
}

/// Reports whether standard input and standard error are both terminals,
/// where a person can answer a question.
fn terminals() -> bool {
    #[expect(
        clippy::disallowed_methods,
        reason = "BASE-5: ask.rs only tests whether standard input is a terminal, because starmap run asks for a secret only when a person sits at the terminal, and reads nothing"
    )]
    let input = io::stdin().is_terminal();
    #[expect(
        clippy::disallowed_methods,
        reason = "BASE-5: ask.rs only tests whether standard error is a terminal, because starmap run asks for a secret only when a person sits at the terminal, and writes nothing"
    )]
    let error = io::stderr().is_terminal();
    input && error
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::can_answer;

    /// Returns a check that counts its calls in `calls` and answers
    /// `answer`.
    fn counted(calls: &Cell<u32>, answer: bool) -> impl FnOnce() -> bool + '_ {
        move || {
            calls.set(calls.get() + 1);
            answer
        }
    }

    #[test]
    fn a_person_at_a_plain_terminal_without_no_input_is_asked() {
        let (terminals, agent) = (Cell::new(0), Cell::new(0));
        assert!(can_answer(
            false,
            counted(&terminals, true),
            counted(&agent, false)
        ));
        assert_eq!((terminals.get(), agent.get()), (1, 1));
    }

    #[test]
    fn a_coding_agent_at_two_terminals_is_not_asked() {
        let (terminals, agent) = (Cell::new(0), Cell::new(0));
        assert!(!can_answer(
            false,
            counted(&terminals, true),
            counted(&agent, true)
        ));
        assert_eq!((terminals.get(), agent.get()), (1, 1));
    }

    #[test]
    fn no_input_or_a_missing_terminal_decides_before_any_agent_is_detected() {
        let (terminals, agent) = (Cell::new(0), Cell::new(0));
        assert!(!can_answer(
            true,
            counted(&terminals, true),
            counted(&agent, false)
        ));
        assert_eq!((terminals.get(), agent.get()), (0, 0));
        assert!(!can_answer(
            false,
            counted(&terminals, false),
            counted(&agent, false)
        ));
        assert_eq!((terminals.get(), agent.get()), (1, 0));
    }
}
