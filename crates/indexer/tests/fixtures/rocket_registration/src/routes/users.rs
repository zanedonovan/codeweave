#[rocket::post("/users")]
pub fn post_users() -> &'static str { "created" }
#[rocket::get("/users")]
pub fn get_user() -> &'static str { "found" }
