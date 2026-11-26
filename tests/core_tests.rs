use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use nettodo::date::is_valid_date;
use nettodo::{
    clean_text, resolve_todo_file_with_context, save_last_opened_file, AppConfig, LineEnding,
    LocationContext, LocationSource, Task, TodoDocument,
};

static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

fn make_temp_dir(label: &str) -> PathBuf {
    let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "nettodo_test_{}_{}_{}",
        std::process::id(),
        id,
        label
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("failed to create temp test dir");
    dir
}

#[test]
fn parses_full_incomplete_task() {
    let line = "(A) 2026-11-20 Investigar disquete do Mozart's Ghost +Gatekeeper +Seguranca @Trabalho @Computador due:2026-11-28 pri:A";
    let task = Task::parse(line);

    assert!(!task.completed);
    assert_eq!(task.completion_date, None);
    assert_eq!(task.priority, Some('A'));
    assert_eq!(task.creation_date.as_deref(), Some("2026-11-20"));
    assert_eq!(task.projects, vec!["+Gatekeeper", "+Seguranca"]);
    assert_eq!(task.contexts, vec!["@Trabalho", "@Computador"]);
    assert_eq!(
        task.metadata,
        vec![
            ("due".to_string(), "2026-11-28".to_string()),
            ("pri".to_string(), "A".to_string()),
        ]
    );
    assert_eq!(task.metadata_value("due"), Some("2026-11-28"));
    assert_eq!(task.clean_text(), "Investigar disquete do Mozart's Ghost");
}

#[test]
fn parses_completed_task_variants() {
    let with_two_dates = "x 2026-11-19 2026-11-15 Remover vírus da demo +Cathedral @Trabalho";
    let t1 = Task::parse(with_two_dates);
    assert!(t1.completed);
    assert_eq!(t1.completion_date.as_deref(), Some("2026-11-19"));
    assert_eq!(t1.creation_date.as_deref(), Some("2026-11-15"));
    assert_eq!(t1.priority, None);
    assert_eq!(t1.clean_text(), "Remover vírus da demo");

    let with_preserved_priority =
        "x 2026-11-20 (B) 2026-11-18 Cancelar assinaturas +ViagemCozumel @NextActions due:2026-11-20";
    let t2 = Task::parse(with_preserved_priority);
    assert!(t2.completed);
    assert_eq!(t2.completion_date.as_deref(), Some("2026-11-20"));
    assert_eq!(t2.priority, Some('B'));
    assert_eq!(t2.creation_date.as_deref(), Some("2026-11-18"));
    assert_eq!(t2.projects, vec!["+ViagemCozumel"]);
    assert_eq!(t2.contexts, vec!["@NextActions"]);
    assert_eq!(t2.metadata_value("due"), Some("2026-11-20"));
    assert_eq!(t2.clean_text(), "Cancelar assinaturas");

    let without_dates = "x Organizar pendrive @Computador +NetTodo";
    let t3 = Task::parse(without_dates);
    assert!(t3.completed);
    assert_eq!(t3.completion_date, None);
    assert_eq!(t3.creation_date, None);
    assert_eq!(t3.clean_text(), "Organizar pendrive");
}

#[test]
fn clean_text_preserves_urls_emails_and_clock_times() {
    let url_line =
        "2026-11-25 Revisar contrato em https://cathedral.example.com/docs +Trabalho @Leitura due:2026-12-05";
    let t_url = Task::parse(url_line);
    assert_eq!(
        t_url.clean_text(),
        "Revisar contrato em https://cathedral.example.com/docs"
    );
    assert_eq!(t_url.metadata, vec![("due".into(), "2026-12-05".into())]);

    let time_line = "(B) 2026-11-22 Pedir pizza na Pizza.net às 20:30 @Casa +Rotina";
    let t_time = Task::parse(time_line);
    assert_eq!(t_time.clean_text(), "Pedir pizza na Pizza.net às 20:30");
    assert!(t_time.metadata.is_empty());

    let email_line = "x 2026-11-22 Responder angela@cathedral.example.com @Computador";
    let t_email = Task::parse(email_line);
    assert_eq!(t_email.contexts, vec!["@Computador"]);
    assert_eq!(t_email.clean_text(), "Responder angela@cathedral.example.com");

    assert_eq!(
        clean_text("(A) 2026-11-21 Confirmar voo para Cozumel +ViagemCozumel @NextActions due:2026-12-01"),
        "Confirmar voo para Cozumel"
    );
}

#[test]
fn validates_calendar_dates_strictly() {
    assert!(is_valid_date("2026-11-26"));
    assert!(is_valid_date("2024-02-29")); // leap year
    assert!(!is_valid_date("2026-02-29")); // non-leap year
    assert!(!is_valid_date("2026-13-01"));
    assert!(!is_valid_date("2026-00-10"));
    assert!(!is_valid_date("26-11-2026"));
}

#[test]
fn toggle_completion_is_lossless_in_memory() {
    let original =
        "(A) 2026-11-20 Investigar disquete +Gatekeeper @Trabalho @Computador due:2026-11-28 rec:+1w";
    let mut task = Task::parse(original);

    // Incomplete -> Completed
    task.toggle_completed_with_date("2026-11-26");
    assert!(task.completed);
    assert_eq!(task.completion_date.as_deref(), Some("2026-11-26"));
    assert_eq!(task.priority, Some('A'));
    assert_eq!(task.creation_date.as_deref(), Some("2026-11-20"));
    assert_eq!(task.projects, vec!["+Gatekeeper"]);
    assert_eq!(task.contexts, vec!["@Trabalho", "@Computador"]);
    assert_eq!(task.metadata_value("due"), Some("2026-11-28"));
    assert_eq!(task.metadata_value("rec"), Some("+1w"));
    assert_eq!(
        task.to_raw_line(),
        "x 2026-11-26 (A) 2026-11-20 Investigar disquete +Gatekeeper @Trabalho @Computador due:2026-11-28 rec:+1w"
    );

    // Completed -> Incomplete (must match original byte-for-byte)
    task.toggle_completed_with_date("2026-11-26");
    assert!(!task.completed);
    assert_eq!(task.completion_date, None);
    assert_eq!(task.priority, Some('A'));
    assert_eq!(task.creation_date.as_deref(), Some("2026-11-20"));
    assert_eq!(task.to_raw_line(), original);
}

#[test]
fn disk_persistence_preserves_all_metadata_blank_lines_and_crlf() {
    let dir = make_temp_dir("disk_crlf");
    let file_path = dir.join("todo.txt");
    let original_content = concat!(
        "(A) 2026-11-20 Tarefa critica +ProjetoX @Trabalho due:2026-12-01\r\n",
        "\r\n",
        "x 2026-11-19 2026-11-15 Tarefa concluida +Cathedral @Computador tag:ok\r\n"
    );
    fs::write(&file_path, original_content).unwrap();

    let mut doc = TodoDocument::load(&file_path).unwrap();
    assert_eq!(doc.line_ending, LineEnding::CrLf);
    assert!(doc.trailing_newline);

    // Toggle line 0 -> completed (writes immediately to disk)
    assert!(doc.toggle_task_with_date(0, "2026-11-26").unwrap());

    let on_disk_after_complete = fs::read_to_string(&file_path).unwrap();
    let expected_completed = concat!(
        "x 2026-11-26 (A) 2026-11-20 Tarefa critica +ProjetoX @Trabalho due:2026-12-01\r\n",
        "\r\n",
        "x 2026-11-19 2026-11-15 Tarefa concluida +Cathedral @Computador tag:ok\r\n"
    );
    assert_eq!(on_disk_after_complete, expected_completed);

    // Reload from disk and toggle line 0 back to incomplete
    let mut reloaded = TodoDocument::load(&file_path).unwrap();
    assert!(!reloaded.toggle_task_with_date(0, "2026-11-26").unwrap());

    let on_disk_restored = fs::read_to_string(&file_path).unwrap();
    assert_eq!(on_disk_restored, original_content);

    // Toggle already-completed line 2 -> incomplete, then back -> completed
    assert!(!reloaded.toggle_task_with_date(2, "2026-11-26").unwrap());
    let after_uncheck = TodoDocument::load(&file_path).unwrap();
    let (_, t2) = after_uncheck.tasks()[1];
    assert!(!t2.completed);
    assert_eq!(
        t2.to_raw_line(),
        "2026-11-15 Tarefa concluida +Cathedral @Computador tag:ok"
    );
    assert_eq!(t2.creation_date.as_deref(), Some("2026-11-15"));
    assert_eq!(t2.projects, vec!["+Cathedral"]);
    assert_eq!(t2.contexts, vec!["@Computador"]);
    assert_eq!(t2.metadata_value("tag"), Some("ok"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn sample_todo_txt_round_trips_every_task_losslessly() {
    let dir = make_temp_dir("sample_roundtrip");
    let sample_src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("todo.txt");
    let sample_copy = dir.join("todo.txt");
    let original = fs::read_to_string(&sample_src).expect("sample todo.txt must exist");
    fs::write(&sample_copy, &original).unwrap();

    let mut doc = TodoDocument::load(&sample_copy).unwrap();
    let indices: Vec<usize> = doc.tasks().iter().map(|(idx, _)| *idx).collect();
    assert!(indices.len() >= 10, "sample todo.txt should be rich");

    // For every incomplete task, toggle ON then OFF and assert exact byte equality.
    for idx in indices {
        let was_completed = match &doc.lines[idx] {
            nettodo::DocumentLine::Task(t) => t.completed,
            _ => continue,
        };
        if !was_completed {
            let before = doc.serialize();
            doc.toggle_task_with_date(idx, "2026-11-26").unwrap();
            doc.toggle_task_with_date(idx, "2026-11-26").unwrap();
            let after = fs::read_to_string(&sample_copy).unwrap();
            assert_eq!(after, before, "task at line {} lost metadata", idx);
        }
    }

    assert_eq!(fs::read_to_string(&sample_copy).unwrap(), original);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn locator_follows_exact_precedence_and_config_ini() {
    let dir = make_temp_dir("locator");
    let env_file_dir = dir.join("env_file");
    let env_dir = dir.join("env_dir");
    let exe_dir = dir.join("exe_dir");
    let custom_dir = dir.join("custom");

    fs::create_dir_all(&env_file_dir).unwrap();
    fs::create_dir_all(&env_dir).unwrap();
    fs::create_dir_all(&exe_dir).unwrap();
    fs::create_dir_all(&custom_dir).unwrap();

    let f_env_file = env_file_dir.join("my_todos.txt");
    let f_env_dir = env_dir.join("todo.txt");
    let f_portable = exe_dir.join("todo.txt");
    let f_custom = custom_dir.join("angela.txt");

    fs::write(&f_env_file, "A\n").unwrap();
    fs::write(&f_env_dir, "B\n").unwrap();
    fs::write(&f_portable, "C\n").unwrap();
    fs::write(&f_custom, "D\n").unwrap();

    save_last_opened_file(&exe_dir, &f_custom).unwrap();
    let loaded_cfg = AppConfig::load(&AppConfig::path_in_dir(&exe_dir)).unwrap();
    assert_eq!(loaded_cfg.last_file.as_deref(), Some(f_custom.as_path()));

    // 1. TODO_FILE wins over everything
    let ctx1 = LocationContext {
        env_todo_file: Some(f_env_file.to_string_lossy().into_owned()),
        env_todo_dir: Some(env_dir.to_string_lossy().into_owned()),
        exe_dir: Some(exe_dir.clone()),
    };
    assert_eq!(
        resolve_todo_file_with_context(&ctx1),
        Some(LocationSource::EnvTodoFile(f_env_file.clone()))
    );

    // 2. TODO_DIR wins when TODO_FILE is absent
    let ctx2 = LocationContext {
        env_todo_file: None,
        env_todo_dir: Some(env_dir.to_string_lossy().into_owned()),
        exe_dir: Some(exe_dir.clone()),
    };
    assert_eq!(
        resolve_todo_file_with_context(&ctx2),
        Some(LocationSource::EnvTodoDir(f_env_dir.clone()))
    );

    // 3. Portable todo.txt next to executable wins when env vars are absent
    let ctx3 = LocationContext {
        env_todo_file: None,
        env_todo_dir: None,
        exe_dir: Some(exe_dir.clone()),
    };
    assert_eq!(
        resolve_todo_file_with_context(&ctx3),
        Some(LocationSource::PortableSibling(f_portable.clone()))
    );

    // 4. config.ini last_file wins when portable todo.txt is removed
    fs::remove_file(&f_portable).unwrap();
    assert_eq!(
        resolve_todo_file_with_context(&ctx3),
        Some(LocationSource::ConfigIni(f_custom.clone()))
    );

    // 5. None when nothing exists (signals UI to open via File -> Open...)
    fs::remove_file(&f_custom).unwrap();
    assert_eq!(resolve_todo_file_with_context(&ctx3), None);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cinematic_view_filters_nextactions_and_shopping_case_insensitively() {
    let t1 = Task::parse("(A) Confirm Airline +ViagemCozumel @nextactions due:2026-11-27");
    let t2 = Task::parse("x 2026-11-24 Stop Newspaper @NextActions");
    let t3 = Task::parse("2026-11-22 Suntan Lotion @shopping");
    let t4 = Task::parse("2026-11-22 Extra Batteries +Shopping");
    let t5 = Task::parse("(B) Pedir pizza @Casa +Rotina");

    assert!(t1.is_next_action());
    assert!(t2.is_next_action());
    assert!(!t3.is_next_action());
    assert!(t3.is_shopping_item());
    assert!(t4.is_shopping_item());
    assert!(!t5.is_next_action());
    assert!(!t5.is_shopping_item());
}

#[test]
fn add_task_and_archive_done_tasks_preserve_metadata_and_write_done_txt() {
    let dir = make_temp_dir("archive_and_add");
    let todo_path = dir.join("todo.txt");
    let done_path = dir.join("done.txt");

    let initial = concat!(
        "x 2026-11-24 (A) 2026-11-18 Stop Newspaper +ViagemCozumel @NextActions due:2026-11-25\n",
        "(A) 2026-11-19 Confirm Airline +ViagemCozumel @NextActions due:2026-11-27\n",
        "x 2026-11-25 Hold Mail +ViagemCozumel @NextActions\n"
    );
    fs::write(&todo_path, initial).unwrap();

    let mut doc = TodoDocument::load(&todo_path).unwrap();
    let new_idx = doc
        .add_task("(B) Comprar passagem @NextActions +Ferias due:2026-12-10")
        .unwrap();
    assert_eq!(new_idx, 3);
    assert_eq!(doc.all_projects(), vec!["+Ferias", "+ViagemCozumel"]);
    assert_eq!(doc.all_contexts(), vec!["@NextActions"]);
    assert_eq!(doc.all_priorities(), vec!['A', 'B']);

    let archived_count = doc.archive_done_tasks().unwrap();
    assert_eq!(archived_count, 2);

    let todo_after = fs::read_to_string(&todo_path).unwrap();
    assert_eq!(
        todo_after,
        concat!(
            "(A) 2026-11-19 Confirm Airline +ViagemCozumel @NextActions due:2026-11-27\n",
            "(B) Comprar passagem @NextActions +Ferias due:2026-12-10\n"
        )
    );

    let done_after = fs::read_to_string(&done_path).unwrap();
    assert_eq!(
        done_after,
        concat!(
            "x 2026-11-24 (A) 2026-11-18 Stop Newspaper +ViagemCozumel @NextActions due:2026-11-25\n",
            "x 2026-11-25 Hold Mail +ViagemCozumel @NextActions\n"
        )
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn config_ini_persists_tray_preferences_alongside_last_file() {
    let dir = make_temp_dir("config_tray_prefs");
    let cfg_path = AppConfig::path_in_dir(&dir);
    let todo_path = dir.join("my_todo.txt");

    let cfg = AppConfig {
        last_file: Some(todo_path.clone()),
        start_minimized: true,
        minimize_to_tray: false,
    };
    cfg.save(&cfg_path).unwrap();

    let loaded = AppConfig::load(&cfg_path).unwrap();
    assert_eq!(loaded, cfg);

    // Updating last_file via save_last_opened_file must preserve tray settings
    let another = dir.join("other.txt");
    save_last_opened_file(&dir, &another).unwrap();
    let loaded2 = AppConfig::load(&cfg_path).unwrap();
    assert_eq!(loaded2.last_file.as_deref(), Some(another.as_path()));
    assert!(loaded2.start_minimized);
    assert!(!loaded2.minimize_to_tray);

    let _ = fs::remove_dir_all(&dir);
}
