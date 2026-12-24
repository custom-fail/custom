fn main() {
    #[cfg(not(feature = "http-interactions"))]
    #[cfg(not(feature = "custom-clients"))]
    #[cfg(not(feature = "gateway"))]
    #[cfg(not(feature = "tasks"))]
    #[cfg(not(feature = "api"))]
    {
        eprintln!(
            "You need to specify features before compiling code\n\tTo compile everything try using `cargo build --features all`"
        );
        std::process::exit(1);
    }

    #[cfg(not(feature = "sqlite"))]
    #[cfg(not(feature = "postgres"))]
    {
        eprintln!(
            "You need to specify a database feature before compiling code\n\tEnable either `sqlite` (default) or `postgres`"
        );
        std::process::exit(1);
    }

    #[cfg(all(feature = "sqlite", feature = "postgres"))]
    {
        eprintln!(
            "Cannot enable both `sqlite` and `postgres` database features at the same time\n\tUse `--no-default-features --features postgres,...` to build with PostgreSQL"
        );
        std::process::exit(1);
    }
}
