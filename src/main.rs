use std::sync::Arc;

use actix_cors::Cors;
use actix_web::{
    App, HttpResponse, HttpServer, get,
    http::header,
    post,
    web::{self},
};
use actix_web_httpauth::extractors::basic::{self, BasicAuth};
use juniper::{EmptySubscription, RootNode, http::GraphQLBatchRequest};
use juniper_actix::graphiql_handler;
use sqlx::{Pool, Sqlite, sqlite::SqlitePoolOptions};

use crate::{
    mutations::Mutation,
    query::Query,
    users::{UserBatcher, UserLoader},
};

mod guard;
mod mutations;
mod pagination;
mod posts;
mod query;
mod users;

type Schema = RootNode<Query, Mutation, EmptySubscription<Ctx>>;

#[derive(Clone)]
pub struct GlobalCtx {
    pub db: Pool<Sqlite>,
}

#[derive(Clone)]
pub struct Ctx {
    pub global: Arc<GlobalCtx>,
    pub auth: Option<BasicAuth>,
    pub user_loader: UserLoader,
}
impl juniper::Context for Ctx {}
impl Ctx {
    pub fn is_logged(self: &Self) -> bool {
        let Some(auth) = &self.auth else {
            return false;
        };

        if auth.user_id() == "Wilovy" && auth.password().unwrap() == "Abecedario09!" {
            true
        } else {
            false
        }
    }
}

#[post("/graphql")]
async fn graphi(
    schema: web::Data<Arc<Schema>>,
    body: web::Json<GraphQLBatchRequest>,
    auth: Option<BasicAuth>,
    gctx: web::Data<GlobalCtx>,
) -> Result<HttpResponse, actix_web::Error> {
    let limits = guard::Limits { max_cost: 2_000 };
    if let Err(message) = guard::check(&body, &limits) {
        return Ok(HttpResponse::BadRequest().json(serde_json::json!({
            "errors": [{ "message": message }]
        })));
    }

    let ctx = Ctx {
        global: (*gctx).clone(),
        auth,
        user_loader: UserLoader::new(UserBatcher {
            db: gctx.db.clone(),
        })
        .with_yield_count(100),
    };
    let response = body.execute(&schema, &ctx).await;
    let status = if response.is_ok() {
        actix_web::http::StatusCode::OK
    } else {
        actix_web::http::StatusCode::BAD_REQUEST
    };
    Ok(HttpResponse::build(status).json(response))
}

#[get("/playground")]
async fn playground() -> Result<HttpResponse, actix_web::Error> {
    graphiql_handler("/graphql", None).await
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    dotenvy::dotenv().ok();

    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let schema = Arc::new(Schema::new(Query, Mutation, EmptySubscription::new()).limit_depth(10));
    let db_url = std::env::var("DATABASE_URL").expect("Unable to find DATABASE_URL");

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect(&db_url)
        .await
        .expect("Error al crear la conexión a la base de datos");

    let _ = sqlx::migrate!("./migrations").run(&pool).await;

    let gctx = GlobalCtx { db: pool };

    HttpServer::new(move || {
        App::new()
            .app_data(web::Data::new(schema.clone()))
            .app_data(web::Data::new(gctx.clone()))
            .app_data(basic::Config::default().realm("graphi"))
            .wrap(
                Cors::default()
                    .allow_any_origin()
                    .allowed_methods(vec!["POST", "GET"])
                    .allowed_headers(vec![header::AUTHORIZATION, header::ACCEPT])
                    .allowed_header(header::CONTENT_TYPE)
                    .supports_credentials()
                    .max_age(3600),
            )
            .service(graphi)
            .service(playground)
    })
    .bind(("127.0.0.1", 8080))?
    .run()
    .await
}
