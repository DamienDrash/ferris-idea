//! The request preview of the Endpoints window in a window of the test harness (`SPEC-0103` v7
//! behaviours 9 and 10, AK-11): the preview shows the selected row's request with its query
//! parameter, path variable and JSON body, follows the selection, and Generate Request writes the
//! same text into `.ferris-idea/generated-requests.http`.

#![cfg(target_os = "macos")]

use ferris_idea_workbench::{GENERATED_REQUESTS, WorkbenchView};
use gpui::{Entity, TestAppContext, VisualTestContext, px};

fn workspace() -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!(
        "ferris-idea-endpoints-preview-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("src/main/java/shop")).unwrap();
    std::fs::create_dir_all(root.join("src/main/resources")).unwrap();
    std::fs::write(
        root.join("src/main/resources/application.properties"),
        "server.port=8085\n",
    )
    .unwrap();
    std::fs::write(
        root.join("src/main/java/shop/ProductController.java"),
        "package shop;\n\n@RestController\n@RequestMapping(\"/api/products\")\npublic class ProductController {\n    @RequestMapping(value = \"/search\", method = RequestMethod.GET)\n    public List<Product> search(@RequestParam String q) { return null; }\n\n    @PutMapping(\"/{id}\")\n    public Product update(\n            @PathVariable(\"id\") long id,\n            @RequestBody Product product) { return product; }\n}\n",
    )
    .unwrap();
    std::fs::write(
        root.join("src/main/java/shop/Product.java"),
        "package shop;\n\npublic class Product {\n    public long id;\n    public String name;\n    public long priceCents;\n}\n",
    )
    .unwrap();
    root.canonicalize().unwrap()
}

fn open(
    root: &std::path::Path,
    cx: &mut TestAppContext,
) -> (Entity<WorkbenchView>, &'static mut VisualTestContext) {
    let root = root.to_path_buf();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&root, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    cx.run_until_parked();
    (bench, cx)
}

const UPDATE: &str = "### ProductController.update\n\
                      PUT http://localhost:8085/api/products/{{id}}\n\
                      Content-Type: application/json\n\
                      \n\
                      {\n  \"id\": 0,\n  \"name\": \"\",\n  \"priceCents\": 0\n}\n";

/// SPEC-0103 v7 AK-11: the preview follows the selection and Generate Request writes its text.
#[gpui::test]
fn the_preview_shows_the_request_that_generate_request_writes(cx: &mut TestAppContext) {
    let root = workspace();
    let (bench, cx) = open(&root, cx);
    bench.update_in(cx, |b, window, cx| b.toggle_endpoints(window, cx));
    // The scan and the requests are read on a background thread.
    for _ in 0..400 {
        cx.run_until_parked();
        let ready = bench.read_with(cx, |b, cx| {
            b.endpoints_view()
                .is_some_and(|v| !v.read(cx).loading() && v.read(cx).texts().len() == 2)
        });
        if ready {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let view = bench.read_with(cx, |b, _| b.endpoints_view().expect("the window"));
    let preview = |prefix: &str, cx: &mut VisualTestContext| {
        view.update(cx, |v, cx| {
            assert!(v.select_text(prefix), "{prefix} in {:?}", v.texts());
            cx.notify();
            v.preview_text()
        })
    };
    assert_eq!(
        preview("GET /api/products/search", cx).as_deref(),
        Some(
            "### ProductController.search\n\
             GET http://localhost:8085/api/products/search?q={{$random.alphanumeric(8)}}\n"
        )
    );
    assert_eq!(
        preview("PUT /api/products/{id}", cx).as_deref(),
        Some(UPDATE)
    );
    // The window draws the preview pane below the list.
    cx.run_until_parked();
    view.update(cx, |v, cx| v.generate_request(cx)).unwrap();
    cx.run_until_parked();
    let written = std::fs::read_to_string(root.join(GENERATED_REQUESTS)).unwrap();
    assert_eq!(
        written, UPDATE,
        "one result for the preview and the file (IMP-0553)"
    );
    let _ = std::fs::remove_dir_all(&root);
}
