use chrono::NaiveDateTime;
use juniper::{GraphQLInputObject, GraphQLObject};
use sqlx::prelude::FromRow;

// pagination!(User);

/// Estructura basica de un usuario
#[derive(GraphQLObject, Clone, FromRow)]
// #[queryable(name = "users")] -> CRUD, Find, Count
#[macros::pagination(table = "users")]
pub struct User {
    #[pagination(asc)]
    pub id: String,
    pub name: String,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

/// Estructura basica de creación de un usuario
#[derive(GraphQLInputObject, Clone, FromRow)]
pub struct CreateUserInput {
    pub name: String,
}

/// Estructura basica de modificación de un usuario
#[derive(GraphQLInputObject, Clone, FromRow)]
pub struct UpdateUserInput {
    pub name: Option<String>,
}
