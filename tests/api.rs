use laravel::testing::prelude::*;

#[laravel::test]
async fn the_api_returns_not_found_for_unknown_routes(app: Application) {
    app.get("/api/version").await.assert_not_found();
}
