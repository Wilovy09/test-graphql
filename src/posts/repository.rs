use crate::{Ctx, pagination::Connection, posts::Post};

pub struct PostsRepository;

impl PostsRepository {
    pub async fn posts(
        ctx: &Ctx,
        first: Option<i32>,
        after: Option<String>,
    ) -> Result<Connection<Post>, String> {
        Post::paginate(&ctx.global.db, first, after)
            .await
            .map_err(|e| e.to_string())
    }
}
