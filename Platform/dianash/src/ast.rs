//! The tree a line parses to: words, redirections, pipelines, control flow, groups, and functions.

/// Where a piece of a word comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartKind {
    Literal,
    Variable,
    /// Parameter expansion with operators such as `${var:-def}`, `${#var}`, `${var#pat}`, `${var%pat}`.
    ParamExpansion,
    /// Raw source, parsed when it is expanded (`$(...)` or backticks).
    CommandSubstitution,
    /// Arithmetic expression inside `$((...))`.
    Arithmetic,
}

/// One differently-sourced piece of a word; `quoted` means expanded without splitting or globbing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordPart {
    pub kind: PartKind,
    pub text: String,
    pub quoted: bool,
}

/// A word with no parts is `''`: one empty argument.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Word {
    pub parts: Vec<WordPart>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RedirectKind {
    /// `>` or `1>`
    Truncate,
    /// `>>` or `1>>`
    Append,
    /// `<`
    Input,
    /// `<<<`
    HereString,
    /// `2>`
    ErrTruncate,
    /// `2>>`
    ErrAppend,
    /// `2>&1`
    ErrToOut,
    /// `1>&2`
    OutToErr,
    /// `&>`
    BothTruncate,
    /// `&>>`
    BothAppend,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Redirection {
    pub kind: RedirectKind,
    pub target: Word,
}

/// `NAME=value`, recognised only in command position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Assignment {
    pub name: String,
    pub value: Word,
}

/// Assignments with no command is itself a valid statement; `words[0]` is the command's name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SimpleCommand {
    pub assignments: Vec<Assignment>,
    pub words: Vec<Word>,
    pub redirections: Vec<Redirection>,
}

/// One stage in a pipeline: either a simple command or a compound command with optional redirections.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stage {
    Simple(SimpleCommand),
    Compound { node: Box<Node>, redirections: Vec<Redirection> },
}

/// Stages joined by `|` or `|&`; `negate` is a leading `!`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pipeline {
    pub stages: Vec<Stage>,
    /// For each pipe between `stages[i]` and `stages[i + 1]`, true when `|&` also pipes stderr.
    pub pipe_stderr: Vec<bool>,
    pub negate: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AndOr {
    And,
    Or,
}

/// Left-associative, with the usual short-circuit rules.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AndOrList {
    pub first: Pipeline,
    pub rest: Vec<(AndOr, Pipeline)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StatementList {
    pub statements: Vec<Node>,
}

/// One `pat1|pat2) body ;;` arm of a `case` statement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaseArm {
    pub patterns: Vec<Word>,
    pub body: StatementList,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Node {
    AndOr(AndOrList),
    /// The first pair is the `if`; the rest are `elif`s, in order.
    If { branches: Vec<(StatementList, StatementList)>, else_body: Option<StatementList> },
    For { var: String, items: Vec<Word>, body: StatementList },
    /// `until` is `while` with the condition's success and failure inverted.
    While { condition: StatementList, body: StatementList, until: bool },
    Case { word: Word, arms: Vec<CaseArm> },
    /// `( ... )` executed in an isolated subshell.
    Subshell(StatementList),
    /// `{ ...; }` executed in the current shell environment.
    Group(StatementList),
    /// `name() { ...; }` shell function definition.
    FunctionDef { name: String, body: Box<Node> },
    Break(usize),
    Continue(usize),
}
