//! OpenAPI documentation

use axum::Router;
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Messenger API Gateway",
        version = "0.1.0",
        description = "REST API for messenger platform"
    ),
    tags(
        (name = "auth", description = "Authentication endpoints"),
        (name = "health", description = "Health check endpoints")
    )
)]
struct ApiDoc;

/// OpenAPI routes
pub fn openapi_routes() -> Router {
    let openapi = ApiDoc::openapi();

    Router::new().merge(SwaggerUi::new("/swagger-ui").url("/api-docs/openapi.json", openapi))
}
