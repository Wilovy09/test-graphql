use uuid::Uuid;

use crate::{
    Ctx,
    pagination::Connection,
    users::models::{CreateUserInput, UpdateUserInput, User},
};

pub struct UserRepository;

/// Esto alch ni jala, pero se ve cool
pub trait ManagmentRepository {
    async fn get_user(ctx: &Ctx, id: String) -> Result<User, sqlx::Error>;
    async fn get_user_page(
        ctx: &Ctx,
        first: Option<i32>,
        after: Option<String>,
    ) -> Result<Connection<User>, sqlx::Error>;
    async fn create_user(ctx: &Ctx, user: CreateUserInput) -> Result<User, sqlx::Error>;
    async fn update_user(
        ctx: &Ctx,
        new_user: UpdateUserInput,
        id: String,
    ) -> Result<User, sqlx::Error>;
}

impl ManagmentRepository for UserRepository {
    async fn get_user(ctx: &Ctx, id: String) -> Result<User, sqlx::Error> {
        let db = &ctx.global.db;
        let user = sqlx::query_as!(User, "SELECT * FROM users WHERE id = ?", id)
            .fetch_one(db)
            .await?;

        Ok(user)
    }

    async fn get_user_page(
        ctx: &Ctx,
        first: Option<i32>,
        after: Option<String>,
    ) -> Result<Connection<User>, sqlx::Error> {
        User::paginate(&ctx.global.db, first, after).await
    }

    async fn create_user(ctx: &Ctx, user: CreateUserInput) -> Result<User, sqlx::Error> {
        let db = &ctx.global.db;
        let user = sqlx::query_as!(
            User,
            "INSERT INTO users (id, name) VALUES (?, ?) RETURNING *",
            Uuid::new_v4().to_string(),
            user.name
        )
        .fetch_one(db)
        .await?;
        Ok(user)
    }

    async fn update_user(
        ctx: &Ctx,
        new_user: UpdateUserInput,
        id: String,
    ) -> Result<User, sqlx::Error> {
        let db = &ctx.global.db;
        let user = sqlx::query_as!(User, "SELECT * FROM users WHERE id = ?", id)
            .fetch_one(db)
            .await?;
        if let Some(new_name) = new_user.name {
            if new_name.is_empty() || new_name.len() <= 1 {
                return Err(sqlx::Error::InvalidArgument(
                    "Too short or empty name".to_string(),
                ));
            }
            return sqlx::query_as!(
                User,
                "UPDATE users SET name = ? WHERE id = ? RETURNING *",
                new_name,
                id
            )
            .fetch_one(db)
            .await;
        }
        Ok(user)
    }
}
