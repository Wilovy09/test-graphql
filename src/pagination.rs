use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use juniper::GraphQLObject;
use serde::{Serialize, de::DeserializeOwned};

pub fn encode_cursor<C: Serialize>(values: &C) -> String {
    let json = serde_json::to_vec(values).expect("cursor serializable");
    URL_SAFE_NO_PAD.encode(json)
}

pub fn decode_cursor<C: DeserializeOwned>(cursor: &str) -> Result<C, sqlx::Error> {
    let invalid = || sqlx::Error::InvalidArgument("Invalid cursor".to_string());
    let bytes = URL_SAFE_NO_PAD.decode(cursor).map_err(|_| invalid())?;
    serde_json::from_slice(&bytes).map_err(|_| invalid())
}

pub struct PageArgs<C> {
    pub first: i32,
    pub limit: i32,
    pub after: Option<C>,
}

impl<C: DeserializeOwned> PageArgs<C> {
    pub fn new(first: Option<i32>, after: Option<String>) -> Result<Self, sqlx::Error> {
        let first = first.unwrap_or(10).clamp(1, 100);
        let after = after.as_deref().map(decode_cursor).transpose()?;
        Ok(Self {
            first,
            limit: first + 1,
            after,
        })
    }
}

#[derive(GraphQLObject, Clone)]
pub struct PageInfo {
    pub start_cursor: Option<String>,
    pub end_cursor: Option<String>,
    pub has_next_page: bool,
}

#[derive(Clone)]
pub struct Edge<T> {
    pub cursor: String,
    pub node: T,
}

#[derive(Clone)]
pub struct Connection<T> {
    pub total_count: i32,
    pub edges: Vec<Edge<T>>,
    pub page_info: PageInfo,
}

impl<T> Connection<T> {
    pub fn from_rows<C>(
        mut rows: Vec<T>,
        args: &PageArgs<C>,
        total_count: i32,
        cursor: impl Fn(&T) -> String, // la macro dice cómo sacar el cursor
    ) -> Self {
        let has_next_page = rows.len() as i32 > args.first;
        rows.truncate(args.first as usize);
        let edges: Vec<Edge<T>> = rows
            .into_iter()
            .map(|node| Edge {
                cursor: cursor(&node),
                node,
            })
            .collect();
        let page_info = PageInfo {
            start_cursor: edges.first().map(|e| e.cursor.clone()),
            end_cursor: edges.last().map(|e| e.cursor.clone()),
            has_next_page,
        };
        Self {
            total_count,
            edges,
            page_info,
        }
    }
}
