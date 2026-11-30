use laravel::Application;
use laravel::testing::MakesHttpRequests;

#[laravel::test]
async fn the_user_page_renders(app: Application) {
    app.get("/users/7")
        .header("x-inertia", "true")
        .header("x-inertia-version", "1")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Users/Show")
        .equals("id", 7)
        .equals("name", "Taylor");
}
