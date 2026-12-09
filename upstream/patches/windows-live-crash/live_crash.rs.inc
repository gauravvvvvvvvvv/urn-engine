
    fn exercise_live_crash(
        session: &mut impl Session,
        old: urn_engine::ViewId,
        viewport: Viewport,
        url: &Url,
        children: &[u32],
    ) {
        let path = std::env::var_os("URN_TEST_RENDERER_EXIT_FILE")
            .expect("crash fixture control file");
        let targets = children.iter().map(|pid| format!("{pid}\n")).collect::<String>();
        std::fs::write(path, targets).expect("signal only original fixture children");
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut crashed = false;
        while Instant::now() < deadline && !crashed {
            for event in session.poll() {
                match event {
                    Event::BackendError(error) => panic!("backend error after renderer exit: {error}"),
                    Event::View { id, event: ViewEvent::Crashed } if id == old => crashed = true,
                    _ => {}
                }
            }
            thread::sleep(Duration::from_millis(5));
        }
        assert!(crashed, "renderer exit was not reported to the embedder");
        println!("live_renderer_exit_notification: passed");

        // A new view must render using the SAME still-running host, not a new
        // engine session. Same-tab recovery and unrelated-tab survival are
        // distinct gates and are not implied by this fixture.
        let replacement = session.create_view(viewport).unwrap();
        session.show(Some(replacement)).unwrap();
        session.focus(replacement, true).unwrap();
        session.navigate(replacement, url).unwrap();
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut ready = false;
        while Instant::now() < deadline && !ready {
            for event in session.poll() {
                match event {
                    Event::BackendError(error) => panic!("backend error: {error}"),
                    Event::View { id, event: ViewEvent::Crashed } if id == replacement =>
                        panic!("replacement view crashed"),
                    Event::View { id, event: ViewEvent::TitleChanged(Some(title)) }
                        if id == replacement && title == "multiprocess-js-42" => ready = true,
                    _ => {}
                }
            }
            thread::sleep(Duration::from_millis(5));
        }
        assert!(ready, "fresh view did not execute JavaScript after renderer exit");
        session.request_screenshot(replacement).unwrap();
        let deadline = Instant::now() + Duration::from_secs(15);
        let mut painted = false;
        while Instant::now() < deadline && !painted {
            for event in session.poll() {
                match event {
                    Event::BackendError(error) => panic!("backend error: {error}"),
                    Event::View { id, event: ViewEvent::Crashed } if id == replacement =>
                        panic!("replacement view crashed"),
                    Event::View { id, event: ViewEvent::Screenshot(result) } if id == replacement => {
                        let image = result.unwrap();
                        assert_eq!((image.width, image.height), (320, 240));
                        let i = (120 * 320 + 160) * 4;
                        assert_eq!(&image.rgba[i..i + 4], &[33, 170, 121, 255]);
                        painted = true;
                    }
                    _ => {}
                }
            }
            thread::sleep(Duration::from_millis(5));
        }
        assert!(painted, "fresh view did not paint after renderer exit");
        let live = content_children(std::process::id());
        assert!(live.iter().any(|pid| !children.contains(pid)), "no new content process");
        assert!(children.iter().all(|pid| !live.contains(pid)), "original content process still live");
        session.destroy_view(replacement).unwrap();
        println!("live_host_fresh_view_after_renderer_exit: passed");
    }

    pub fn live_renderer_crash() {
        struct ControlFile(std::path::PathBuf);
        impl Drop for ControlFile {
            fn drop(&mut self) {
                let _ = std::fs::remove_file(&self.0);
            }
        }
        let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
            .unwrap().as_nanos();
        let path = std::env::temp_dir().join(format!("urn-crash-fixture-{}-{nonce}.txt", std::process::id()));
        let file = std::fs::OpenOptions::new().write(true).create_new(true).open(&path).unwrap();
        drop(file);
        let control = ControlFile(path);
        let mut host = HostGuard(Command::new(std::env::current_exe().unwrap())
            .arg("--renderer-crash-fixture")
            .env("URN_TEST_RENDERER_EXIT_FILE", &control.0)
            .spawn().expect("start isolated renderer crash host"));
        let pid = host.0.id();
        let deadline = Instant::now() + Duration::from_secs(120);
        loop {
            if let Some(status) = host.0.try_wait().unwrap() {
                assert!(status.success(), "live renderer crash fixture failed: {status}");
                break;
            }
            assert!(Instant::now() < deadline, "live renderer crash fixture timed out");
            thread::sleep(Duration::from_millis(25));
        }
        assert!(content_children(pid).is_empty(), "live crash fixture leaked children");
    }

