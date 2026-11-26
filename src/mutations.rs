use crate::{
    Ctx,
    users::{CreateUserInput, ManagmentRepository, UpdateUserInput, User, UserRepository},
};

#[derive(Clone)]
pub struct Mutation;

#[juniper::graphql_object]
#[graphql_object(context=Ctx)]
impl Mutation {
    async fn create_user(ctx: &Ctx, user: CreateUserInput) -> Result<User, String> {
        if ctx.is_logged() {
            UserRepository::create_user(ctx, user)
                .await
                .map_err(|err| err.to_string())
        } else {
            Err(String::from("Who are u"))
        }
    }

    async fn update_user(ctx: &Ctx, id: String, user: UpdateUserInput) -> Result<User, String> {
        if ctx.is_logged() {
            UserRepository::update_user(ctx, user, id)
                .await
                .map_err(|err| err.to_string())
        } else {
            Err(String::from("Who are u bitch"))
        }
    }
}
