use rocket::routes;
use rocket::catchers;
mod routes;
mod decoy;
#[rocket::catch(404)]
fn not_found() -> &'static str { "not found" }
pub fn build_app() -> rocket::Rocket<rocket::Build> {
    rocket::build()
        .mount("/api", routes![routes::users::post_users, routes::users::get_user])
        .register("/", catchers![not_found])
}
