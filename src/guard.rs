use std::collections::HashSet;

use async_graphql_parser::{
    parse_query,
    types::{ExecutableDocument, Field, Selection, SelectionSet},
};
use async_graphql_value::Value as GqlValue;
use juniper::http::{GraphQLBatchRequest, GraphQLRequest};
use serde_json::Value as JsonValue;

// Estos son los campos que retornan una Connectionn y usar first
const CONNECTIONS: &[&str] = &["users", "posts"];
const DEFAULT_FIRST: u64 = 10;
const MAX_FIRST: u64 = 100;

pub struct Limits {
    pub max_cost: u64,
}

struct Walker<'a> {
    doc: &'a ExecutableDocument,
    vars: &'a JsonValue,
}

impl Walker<'_> {
    fn cost(&self, set: &SelectionSet, visiting: &mut HashSet<String>) -> u64 {
        set.items
            .iter()
            .map(|sel| match &sel.node {
                Selection::Field(f) if is_introspection(&f.node) => 0,
                Selection::Field(f) => {
                    let children = self.cost(&f.node.selection_set.node, visiting);
                    1u64.saturating_add(self.multiplier(&f.node).saturating_mul(children))
                }
                Selection::InlineFragment(fr) => self.cost(&fr.node.selection_set.node, visiting),
                Selection::FragmentSpread(sp) => {
                    self.with_fragment(&sp.node.fragment_name.node, visiting, |s, v| {
                        self.cost(s, v)
                    })
                }
            })
            .fold(0u64, u64::saturating_add)
    }

    /// Expande un fragment protegiendo contra ciclos (`A -> B -> A`).
    fn with_fragment<T: Default>(
        &self,
        name: &str,
        visiting: &mut HashSet<String>,
        f: impl Fn(&SelectionSet, &mut HashSet<String>) -> T,
    ) -> T {
        if !visiting.insert(name.to_string()) {
            return T::default();
        }
        let out = self
            .doc
            .fragments
            .iter()
            .find(|(n, _)| n.as_str() == name)
            .map(|(_, frag)| f(&frag.node.selection_set.node, visiting))
            .unwrap_or_default();
        visiting.remove(name);
        out
    }
    /// Cuántas veces se repiten los hijos de este campo
    fn multiplier(&self, field: &Field) -> u64 {
        let first = field
            .arguments
            .iter()
            .find(|(name, _)| name.node.as_str() == "first")
            .and_then(|(_, value)| match &value.node {
                GqlValue::Number(n) => n.as_u64(),
                GqlValue::Variable(var) => self.vars.get(var.as_str()).and_then(JsonValue::as_u64),
                _ => None,
            });

        match first {
            Some(n) => n.clamp(1, MAX_FIRST),
            None if CONNECTIONS.contains(&field.name.node.as_str()) => DEFAULT_FIRST,
            None => 1,
        }
    }
}

fn is_introspection(field: &Field) -> bool {
    field.name.node.starts_with("__")
}

pub fn check(batch: &GraphQLBatchRequest, limits: &Limits) -> Result<(), String> {
    match batch {
        GraphQLBatchRequest::Single(req) => check_request(req, limits),
        GraphQLBatchRequest::Batch(reqs) => reqs.iter().try_for_each(|r| check_request(r, limits)),
    }
}

pub fn check_request(req: &GraphQLRequest, limits: &Limits) -> Result<(), String> {
    let vars = serde_json::to_value(&req.variables).unwrap_or(JsonValue::Null);
    check_query(&req.query, &vars, limits)
}

pub fn check_query(query: &str, vars: &JsonValue, limits: &Limits) -> Result<(), String> {
    // Si truena, que Juniper devuelva su error
    let Ok(doc) = parse_query(query) else {
        return Ok(());
    };
    let walker = Walker { doc: &doc, vars };

    for (_, op) in doc.operations.iter() {
        let set = &op.node.selection_set.node;

        let cost = walker.cost(set, &mut HashSet::new());
        if cost > limits.max_cost {
            return Err(format!(
                "Query demasiado costosa: {cost} (máximo {}",
                limits.max_cost
            ));
        }
    }
    Ok(())
}
