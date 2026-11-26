use chrono::NaiveDateTime;
use juniper::graphql_interface;

use crate::{Ctx, users::User};

#[macros::pagination(table = "posts", context = crate::Ctx)]
pub struct Post {
    #[pagination(asc)]
    pub id: String,
    pub author_id: String,
    pub title: String,
    pub content: String,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

#[graphql_interface]
#[graphql(for = Post, enum = PostEnum, context = Ctx)]
trait PostRules {
    fn id(&self) -> &str;
}

#[juniper::graphql_object]
#[graphql(context = Ctx, impl = [PostEnum])]
impl Post {
    fn id(&self) -> &str {
        &self.id
    }

    pub async fn author(&self, ctx: &Ctx) -> Result<User, String> {
        ctx.user_loader
            .try_load(self.author_id.clone())
            .await
            .map_err(|_| format!("No existe el usuario `{}`", self.author_id))?
            .map_err(|e| e.to_string())
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn content(&self) -> &str {
        &self.content
    }

    pub fn created_at(&self) -> NaiveDateTime {
        self.created_at
    }

    pub fn updated_at(&self) -> NaiveDateTime {
        self.updated_at
    }
}
