/*!
 * Build script. `sqlx::migrate!` copies the files in `src/db/migrations` into
 * the binary at compile time, but Cargo only watches `.rs` files by default:
 * without this, adding a migration alone would not trigger a rebuild and the
 * new migration would silently be missing from the binary.
 */

fn main() {
    println!("cargo:rerun-if-changed=src/db/migrations");
}
