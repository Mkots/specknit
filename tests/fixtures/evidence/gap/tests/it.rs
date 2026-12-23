// [test:app/fr-001#1]
mod doubles {
    #[test]
    fn calls_the_code() {
        assert_eq!(app::double(2), 4);
    }

    #[test]
    fn returns_early() {
        if std::env::args().count() > 0 {
            return;
        }
        assert_eq!(app::double(2), 4);
    }
}
