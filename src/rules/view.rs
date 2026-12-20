use super::{Language, StrDoc};
use ast_grep_core::{
    Doc, Position,
    source::{Edit, SgNode},
};
use std::{borrow::Cow, ops::Range, rc::Rc};

type Source = StrDoc<Language>;
type Raw<'a> = <Source as Doc>::Node<'a>;

#[derive(Clone, Copy, Default, serde::Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(super) enum Syntax {
    #[default]
    Exact,
    Values,
    Groups,
    Operands,
}

#[derive(Clone)]
pub(super) struct View(Rc<Source>, Syntax);

impl View {
    pub(super) fn new(doc: Source) -> Self {
        Self(Rc::new(doc), Syntax::Exact)
    }
    pub(super) fn with(&self, syntax: Syntax) -> Self {
        Self(self.0.clone(), syntax)
    }
}

impl Doc for View {
    type Lang = Language;
    type Source = String;
    type Node<'a> = Expression<'a>;
    fn get_lang(&self) -> &Language {
        self.0.get_lang()
    }
    fn get_source(&self) -> &String {
        self.0.get_source()
    }
    fn do_edit(&mut self, _: &Edit<String>) -> Result<(), String> {
        Err("read-only syntax tree".into())
    }
    fn get_node_text<'a>(&'a self, n: &Expression<'a>) -> Cow<'a, str> {
        self.0.get_node_text(&n.0)
    }
    fn root_node(&self) -> Expression<'_> {
        Expression(self.0.root_node(), self.1)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Expression<'a>(Raw<'a>, Syntax);

impl<'a> Expression<'a> {
    pub(super) fn damaged(self) -> bool {
        self.0.has_error()
    }

    pub(super) fn asserted(self) -> bool {
        self.0.parent().is_some_and(|n| n.kind() == "as_expression")
    }

    fn wrapper(self) -> bool {
        (match self.1 {
            Syntax::Exact => false,
            Syntax::Groups => self.0.kind() == "parenthesized_expression",
            Syntax::Values => matches!(self.0.kind(), "parenthesized_expression" | "as_expression"),
            Syntax::Operands => matches!(
                self.0.kind(),
                "parenthesized_expression" | "as_expression" | "satisfies_expression"
            ),
        }) && !self.0.has_error()
    }

    fn inner(mut self) -> Self {
        while self.wrapper() {
            let Some(child) = SgNode::named_children(&self.0).find(|c| !c.is_extra()) else {
                break;
            };
            self.0 = child;
        }
        self
    }

    fn visible(self, child: Raw<'a>) -> bool {
        self.1 != Syntax::Values
            || !matches!(self.0.kind(), "call_expression" | "new_expression")
            || !matches!(child.kind(), "type_arguments" | "optional_chain" | "?.")
    }
}

impl<'a> SgNode<'a> for Expression<'a> {
    fn ancestors(&self, root: Self) -> impl Iterator<Item = Self> {
        SgNode::ancestors(&self.0, root.0)
            .map(|n| Self(n, self.1))
            .filter(|n| !n.wrapper())
    }

    fn parent(&self) -> Option<Self> {
        let mut parent = Self(self.0.parent()?, self.1);
        while parent.wrapper() {
            parent.0 = parent.0.parent()?;
        }
        Some(parent)
    }

    fn children(&self) -> impl ExactSizeIterator<Item = Self> {
        SgNode::children(&self.0)
            .filter(|n| self.visible(*n))
            .map(|n| Self(n, self.1).inner())
            .collect::<Vec<_>>()
            .into_iter()
    }

    fn kind(&self) -> Cow<'_, str> {
        Cow::Borrowed(self.0.kind())
    }
    fn kind_id(&self) -> u16 {
        self.0.kind_id()
    }
    fn node_id(&self) -> usize {
        self.0.id()
    }
    fn range(&self) -> Range<usize> {
        self.0.byte_range()
    }
    fn start_pos(&self) -> Position {
        SgNode::start_pos(&self.0)
    }
    fn end_pos(&self) -> Position {
        SgNode::end_pos(&self.0)
    }
    fn is_named(&self) -> bool {
        self.0.is_named()
    }
    fn is_leaf(&self) -> bool {
        SgNode::is_leaf(&self.0)
    }
    fn is_named_leaf(&self) -> bool {
        SgNode::is_named_leaf(&self.0)
    }
    fn is_missing(&self) -> bool {
        self.0.is_missing()
    }
    fn is_error(&self) -> bool {
        self.0.is_error()
    }
    fn is_extra(&self) -> bool {
        self.0.is_extra()
    }
    fn field(&self, name: &str) -> Option<Self> {
        self.0
            .child_by_field_name(name)
            .filter(|n| self.visible(*n))
            .map(|n| Self(n, self.1).inner())
    }
    fn field_children(&self, id: Option<u16>) -> impl Iterator<Item = Self> {
        SgNode::field_children(&self.0, id)
            .filter(|n| self.visible(*n))
            .map(|n| Self(n, self.1).inner())
    }
    fn child_by_field_id(&self, id: u16) -> Option<Self> {
        self.0
            .child_by_field_id(id)
            .filter(|n| self.visible(*n))
            .map(|n| Self(n, self.1).inner())
    }
}
