// Ported from packages/core/src/query/expr_schema.ts (piovium/genius-invokation).
//! Runtime description of the query S-expression grammar (the TS file is mostly
//! type-level inference, this Rust version preserves the concrete rule tables).
#![allow(dead_code, non_snake_case)]

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArbitraryKind {
    Number,
    String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub use_: Option<String>,
    pub enum_: Option<Vec<String>>,
    pub arbitrary: Option<ArbitraryKind>,
    pub list: Option<Box<Rule>>,
    pub leading: Option<String>,
    pub args: Option<Vec<Argument>>,
    pub restArgs: Option<Box<Argument>>,
    pub description: Option<String>,
}

impl Rule {
    pub fn new() -> Self {
        Self {
            use_: None,
            enum_: None,
            arbitrary: None,
            list: None,
            leading: None,
            args: None,
            restArgs: None,
            description: None,
        }
    }
    pub fn use_(name: &str) -> Self {
        Self {
            use_: Some(name.to_string()),
            ..Self::new()
        }
    }
    pub fn enum_(values: &[&str]) -> Self {
        Self {
            enum_: Some(values.iter().map(|v| v.to_string()).collect()),
            ..Self::new()
        }
    }
    pub fn arbitrary(kind: ArbitraryKind) -> Self {
        Self {
            arbitrary: Some(kind),
            ..Self::new()
        }
    }
    pub fn list(inner: Rule) -> Self {
        Self {
            list: Some(Box::new(inner)),
            ..Self::new()
        }
    }
    pub fn leading(leading: &str) -> Self {
        Self {
            leading: Some(leading.to_string()),
            ..Self::new()
        }
    }
    pub fn with_args(mut self, args: Vec<Argument>) -> Self {
        self.args = Some(args);
        self
    }
    pub fn with_rest_args(mut self, rest: Argument) -> Self {
        self.restArgs = Some(Box::new(rest));
        self
    }
    pub fn with_description(mut self, description: &str) -> Self {
        self.description = Some(description.to_string());
        self
    }
}

impl Default for Rule {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Argument {
    pub name: String,
    pub rule: Rule,
}

impl Argument {
    pub fn new(name: &str, rule: Rule) -> Self {
        Self {
            name: name.to_string(),
            rule,
        }
    }
    pub fn use_(name: &str, non_terminal: &str) -> Self {
        Self::new(name, Rule::use_(non_terminal))
    }
    pub fn enum_(name: &str, values: &[&str]) -> Self {
        Self::new(name, Rule::enum_(values))
    }
    pub fn arbitrary(name: &str, kind: ArbitraryKind) -> Self {
        Self::new(name, Rule::arbitrary(kind))
    }
    pub fn list(name: &str, inner: Rule) -> Self {
        Self::new(name, Rule::list(inner))
    }
    pub fn rest(name: &str, non_terminal: &str) -> Self {
        Self::new(name, Rule::use_(non_terminal))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct NonTerminalConfig {
    pub rules: Vec<Rule>,
    pub description: Option<String>,
}

impl NonTerminalConfig {
    pub fn new(rules: Vec<Rule>) -> Self {
        Self {
            rules,
            description: None,
        }
    }
    pub fn with_description(mut self, description: &str) -> Self {
        self.description = Some(description.to_string());
        self
    }
}

fn define_non_terminal(rules: Vec<Rule>) -> NonTerminalConfig {
    NonTerminalConfig::new(rules)
}

#[derive(Clone, Debug, PartialEq)]
pub struct NonTerminalsConfig {
    pub Query: NonTerminalConfig,
    pub UnorderedQuery: NonTerminalConfig,
    pub OrderedQuery: NonTerminalConfig,
    pub PrimaryQuery: NonTerminalConfig,
    pub CompositeQuery: NonTerminalConfig,
    pub VariableSpec: NonTerminalConfig,
    pub OrderBySpec: NonTerminalConfig,
    pub BooleanExpression: NonTerminalConfig,
    pub NumericalExpression: NonTerminalConfig,
}

impl Default for NonTerminalsConfig {
    fn default() -> Self {
        Self::new()
    }
}

impl NonTerminalsConfig {
    pub fn new() -> Self {
        let binary_num_args = |op: &str| {
            Rule::leading(op)
                .with_args(vec![
                    Argument::use_("lhs", "NumericalExpression"),
                    Argument::use_("rhs", "NumericalExpression"),
                ])
        };
        let unary_num_args = |op: &str| {
            Rule::leading(op).with_args(vec![Argument::use_("rhs", "NumericalExpression")])
        };

        let Query = define_non_terminal(vec![
            Rule::use_("UnorderedQuery"),
            Rule::use_("OrderedQuery"),
        ]);

        let UnorderedQuery = define_non_terminal(vec![
            Rule::use_("PrimaryQuery"),
            Rule::use_("CompositeQuery"),
        ]);

        let OrderedQuery = define_non_terminal(vec![Rule::leading("orderBy")
            .with_args(vec![
                Argument::use_("targetQuery", "UnorderedQuery"),
                Argument::list("orderBySpec", Rule::use_("OrderBySpec")),
                Argument::arbitrary("limit", ArbitraryKind::Number),
            ])]);

        let PrimaryQuery = define_non_terminal(vec![
            Rule::leading("who")
                .with_args(vec![Argument::enum_("whoSpec", &["my", "opp"])]),
            Rule::leading("type").with_args(vec![Argument::enum_(
                "typeSpec",
                &[
                    "character",
                    "equipment",
                    "status",
                    "combatStatus",
                    "summon",
                    "support",
                    "eventCard",
                    "attachment",
                ],
            )]),
            Rule::leading("area")
                .with_args(vec![
                    Argument::enum_(
                        "areaSpec",
                        &[
                            "characters",
                            "combatStatuses",
                            "summons",
                            "supports",
                            "hands",
                            "pile",
                        ],
                    ),
                    Argument::enum_("byPath", &["true", "false"]).new_with_description(
                        "Whether use the `path` semantics to filter the area, which means the equipments/statuses attached to characters and attachments attached on hand/pile cards are not considered when byPath is true",
                    ),
                ]),
            Rule::leading("onStage"),
            Rule::leading("offStage"),
            Rule::leading("position").with_args(vec![Argument::enum_(
                "positionSpec",
                &["active", "standby", "prev", "next"],
            )]),
            Rule::leading("defeated").with_args(vec![Argument::enum_(
                "defeatedSpec",
                &["only", "ignore"],
            )]),
            Rule::leading("variables")
                .with_args(vec![Argument::use_("variableSpec", "VariableSpec")]),
            Rule::leading("id")
                .with_args(vec![Argument::arbitrary("idValue", ArbitraryKind::Number)]),
            Rule::leading("definition").with_args(vec![Argument::arbitrary(
                "definitionId",
                ArbitraryKind::Number,
            )]),
            Rule::leading("tag").with_args(vec![Argument::arbitrary(
                "tagValue",
                ArbitraryKind::String,
            )]),
            Rule::leading("tagOf").with_args(vec![
                Argument::enum_("tagType", &["element", "weapon"]),
                Argument::use_("referencedQuery", "UnorderedQuery"),
            ]),
        ]);

        let CompositeQuery = define_non_terminal(vec![
            Rule::leading("intersection")
                .with_rest_args(Argument::rest("operands", "UnorderedQuery"))
                .with_description(
                    "Note: When no arguments are provided, i.e. (intersection), the expression matches all entities.",
                ),
            Rule::leading("union")
                .with_rest_args(Argument::rest("operands", "UnorderedQuery")),
            Rule::leading("orElse").with_args(vec![
                Argument::use_("lhs", "UnorderedQuery"),
                Argument::use_("rhs", "UnorderedQuery"),
            ]),
            Rule::leading("exclude").with_args(vec![
                Argument::use_("lhs", "UnorderedQuery"),
                Argument::use_("rhs", "UnorderedQuery"),
            ]),
            Rule::leading("not")
                .with_args(vec![Argument::use_("operand", "UnorderedQuery")]),
            Rule::leading("has")
                .with_args(vec![Argument::use_("operand", "UnorderedQuery")]),
            Rule::leading("at")
                .with_args(vec![Argument::use_("operand", "UnorderedQuery")]),
            Rule::leading("with")
                .with_args(vec![Argument::use_("operand", "UnorderedQuery")]),
            Rule::leading("on")
                .with_args(vec![Argument::use_("operand", "UnorderedQuery")]),
            Rule::leading("recentOppFrom")
                .with_args(vec![Argument::use_("operand", "UnorderedQuery")]),
        ]);

        let VariableSpec = define_non_terminal(vec![
            Rule::leading("expr")
                .with_args(vec![Argument::use_("expression", "BooleanExpression")]),
            Rule::leading("fn").with_args(vec![Argument::arbitrary(
                "fnCode",
                ArbitraryKind::String,
            )
            .new_with_description(
                "JS Function body, receives a object containing variable values, returns boolean",
            )]),
        ]);

        let OrderBySpec = define_non_terminal(vec![
            Rule::leading("expr")
                .with_args(vec![Argument::use_("expression", "NumericalExpression")]),
            Rule::leading("fn").with_args(vec![Argument::arbitrary(
                "fnCode",
                ArbitraryKind::String,
            )
            .new_with_description(
                "JS Function body, receives a object containing variable values, returns number",
            )]),
        ]);

        let BooleanExpression = define_non_terminal(vec![
            Rule::leading("not")
                .with_args(vec![Argument::use_("operand", "BooleanExpression")]),
            Rule::leading("and").with_rest_args(Argument::rest("operands", "BooleanExpression")),
            Rule::leading("or").with_rest_args(Argument::rest("operands", "BooleanExpression")),
            binary_num_args(">"),
            binary_num_args(">="),
            binary_num_args("="),
            binary_num_args("<="),
            binary_num_args("<"),
            binary_num_args("!="),
        ]);

        let NumericalExpression = define_non_terminal(vec![
            Rule::arbitrary(ArbitraryKind::String)
                .with_description("Use the value read from a variable name"),
            Rule::arbitrary(ArbitraryKind::Number)
                .with_description("Arbitrary constant number"),
            Rule::leading("special:diceCost")
                .with_args(vec![])
                .with_description("Returns the dice cost of this card."),
            Rule::leading("special:inInitialPile")
                .with_args(vec![])
                .with_description("Returns 1 if the card is in player's initial pile, otherwise 0."),
            Rule::leading("+").with_rest_args(Argument::rest("operands", "NumericalExpression")),
            Rule::leading("*").with_rest_args(Argument::rest("operands", "NumericalExpression")),
            unary_num_args("-"),
            binary_num_args("-"),
            unary_num_args("/"),
            binary_num_args("/"),
            binary_num_args("%"),
            Rule::leading("min").with_rest_args(Argument::rest("operands", "NumericalExpression")),
            Rule::leading("max").with_rest_args(Argument::rest("operands", "NumericalExpression")),
        ]);

        Self {
            Query,
            UnorderedQuery,
            OrderedQuery,
            PrimaryQuery,
            CompositeQuery,
            VariableSpec,
            OrderBySpec,
            BooleanExpression,
            NumericalExpression,
        }
    }
}

impl Argument {
    fn new_with_description(mut self, description: &str) -> Self {
        self.rule.description = Some(description.to_string());
        self
    }
}
