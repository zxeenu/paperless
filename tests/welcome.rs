use laravel::testing::prelude::*;

#[laravel::test]
async fn the_welcome_page_redirects_guests_to_login(app: Application) {
    app.get("/").await.assert_redirect();
}
