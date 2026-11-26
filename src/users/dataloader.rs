use std::sync::Arc;

use sqlx::SqlitePool;

use crate::users::User;

pub type UserLoader =
    dataloader::cached::Loader<String, Result<User, Arc<sqlx::Error>>, UserBatcher>;

pub struct UserBatcher {
    pub db: SqlitePool,
}

impl dataloader::BatchFn<String, Result<User, Arc<sqlx::Error>>> for UserBatcher {
    async fn load(
        &mut self,
        ids: &[String],
    ) -> std::collections::HashMap<String, Result<User, Arc<sqlx::Error>>> {
        let json_ids = serde_json::to_string(ids).unwrap();
        let r = sqlx::query_as!(
            User,
            r#"
        SELECT * FROM users WHERE id in (SELECT  value FROM json_each(?))
        "#,
            json_ids
        )
        .fetch_all(&self.db)
        .await;

        match r {
            Ok(users) => users.into_iter().map(|u| (u.id.clone(), Ok(u))).collect(),
            Err(e) => {
                let e = Arc::new(e);
                ids.iter().map(|id| (id.clone(), Err(e.clone()))).collect()
            }
        }
    }
}
