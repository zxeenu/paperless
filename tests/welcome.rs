use laravel::testing::prelude::*;

#[laravel::test]
async fn the_welcome_page_renders_for_guests(app: Application) {
    app.get("/").await.assert_ok();
}
