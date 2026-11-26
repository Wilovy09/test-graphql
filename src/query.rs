use crate::{
    Ctx,
    pagination::Connection,
    posts::{Post, PostsRepository},
    users::{ManagmentRepository, User, UserRepository},
};

#[derive(Clone)]
pub struct Query;

#[juniper::graphql_object]
#[graphql_object(context = Ctx)]
impl Query {
    async fn user(ctx: &Ctx, id: String) -> Result<User, String> {
        UserRepository::get_user(ctx, id)
            .await
            .map_err(|e| e.to_string())
    }

    async fn users(
        ctx: &Ctx,
        first: Option<i32>,
        after: Option<String>,
    ) -> Result<Connection<User>, String> {
        UserRepository::get_user_page(ctx, first, after)
            .await
            .map_err(|op| op.to_string())
    }

    async fn posts(
        ctx: &Ctx,
        first: Option<i32>,
        after: Option<String>,
    ) -> Result<Connection<Post>, String> {
        PostsRepository::posts(ctx, first, after)
            .await
            .map_err(|op| op.to_string())
    }
}
