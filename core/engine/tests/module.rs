#![allow(unused_crate_dependencies, missing_docs)]

use std::cell::RefCell;
use std::future;
use std::rc::Rc;

use boa_engine::builtins::promise::PromiseState;
use boa_engine::module::{ModuleLoader, Referrer};
use boa_engine::{Context, JsResult, JsString, Module, Source, js_string};

#[test]
fn test_json_module_from_str() {
    struct TestModuleLoader(JsString);
    impl ModuleLoader for TestModuleLoader {
        fn load_imported_module(
            self: Rc<Self>,
            _referrer: Referrer,
            request: boa_engine::module::ModuleRequest,
            context: &RefCell<&mut Context>,
        ) -> impl Future<Output = JsResult<Module>> {
            assert_eq!(request.specifier().to_std_string_escaped(), "basic");
            let src = self.0.clone();

            future::ready(Ok(
                Module::parse_json(src, &mut context.borrow_mut()).unwrap()
            ))
        }
    }

    let json_string = js_string!(r#"{"key":"value","other":123}"#);
    let mut context = Context::builder()
        .module_loader(Rc::new(TestModuleLoader(json_string.clone())))
        .build()
        .unwrap();

    let source = Source::from_bytes(
        b"
        import basic_json from 'basic';
        export let json = basic_json;
    ",
    );

    let module = Module::parse(source, None, &mut context).unwrap();
    let promise = module.load_link_evaluate(&mut context);
    context.run_jobs().unwrap();

    match promise.state() {
        PromiseState::Pending => {}
        PromiseState::Fulfilled(v) => {
            assert!(v.is_undefined());
        }
        PromiseState::Rejected(e) => {
            panic!("Unexpected error: {:?}", e.to_string(&mut context).unwrap());
        }
    }

    let json = module
        .namespace(&mut context)
        .get(js_string!("json"), &mut context)
        .unwrap();

    assert_eq!(
        JsString::from(json.to_json(&mut context).unwrap().unwrap().to_string()),
        json_string
    );
}

#[test]
fn test_json_module_dynamic_import() {
    struct TestModuleLoader(JsString);
    impl ModuleLoader for TestModuleLoader {
        fn load_imported_module(
            self: Rc<Self>,
            _referrer: Referrer,
            request: boa_engine::module::ModuleRequest,
            context: &RefCell<&mut Context>,
        ) -> impl Future<Output = JsResult<Module>> {
            assert_eq!(request.specifier().to_std_string_escaped(), "basic");

            // Verify attributes were passed correctly
            let type_attr = request
                .get_attribute("type")
                .expect("should have type attribute");
            assert_eq!(type_attr.to_std_string_escaped(), "json");

            let src = self.0.clone();
            future::ready(Ok(
                Module::parse_json(src, &mut context.borrow_mut()).unwrap()
            ))
        }
    }

    let json_content = js_string!(r#"{"key":"value","other":123}"#);
    let mut context = Context::builder()
        .module_loader(Rc::new(TestModuleLoader(json_content.clone())))
        .build()
        .unwrap();

    let source = Source::from_bytes(
        b"
        export let p = import('basic', { with: { type: 'json' } });
    ",
    );

    let module = Module::parse(source, None, &mut context).unwrap();
    let promise = module.load_link_evaluate(&mut context);
    context.run_jobs().unwrap();

    match promise.state() {
        PromiseState::Fulfilled(_) => {}
        _ => panic!("Module evaluation failed"),
    }

    // Get the exported promise 'p'
    let p = module
        .namespace(&mut context)
        .get(js_string!("p"), &mut context)
        .unwrap();

    let p_obj = p.as_promise().unwrap();
    context.run_jobs().unwrap();

    match p_obj.state() {
        PromiseState::Fulfilled(module_ns) => {
            let default_export = module_ns
                .as_object()
                .unwrap()
                .get(js_string!("default"), &mut context)
                .unwrap();

            assert_eq!(
                JsString::from(
                    default_export
                        .to_json(&mut context)
                        .unwrap()
                        .unwrap()
                        .to_string()
                ),
                json_content
            );
        }
        PromiseState::Rejected(e) => {
            panic!(
                "Dynamic import failed: {:?}",
                e.to_string(&mut context).unwrap()
            );
        }
        PromiseState::Pending => panic!("Dynamic import is still pending"),
    }
}

#[test]
fn test_json_module_static_import_with_attributes() {
    struct TestModuleLoader(JsString);
    impl ModuleLoader for TestModuleLoader {
        fn load_imported_module(
            self: Rc<Self>,
            _referrer: Referrer,
            request: boa_engine::module::ModuleRequest,
            context: &RefCell<&mut Context>,
        ) -> impl Future<Output = JsResult<Module>> {
            assert_eq!(request.specifier().to_std_string_escaped(), "basic");

            let type_attr = request
                .get_attribute("type")
                .expect("should have type attribute");
            assert_eq!(type_attr.to_std_string_escaped(), "json");

            let src = self.0.clone();
            future::ready(Ok(
                Module::parse_json(src, &mut context.borrow_mut()).unwrap()
            ))
        }
    }

    let json_string = js_string!(r#"{"static":"import"}"#);
    let mut context = Context::builder()
        .module_loader(Rc::new(TestModuleLoader(json_string.clone())))
        .build()
        .unwrap();

    let source = Source::from_bytes(
        b"
        import json from 'basic' with { type: 'json' };
        export let value = json;
    ",
    );

    let module = Module::parse(source, None, &mut context).unwrap();
    let promise = module.load_link_evaluate(&mut context);
    context.run_jobs().unwrap();

    assert_eq!(
        promise.state(),
        PromiseState::Fulfilled(boa_engine::JsValue::undefined())
    );

    let value = module
        .namespace(&mut context)
        .get(js_string!("value"), &mut context)
        .unwrap();

    assert_eq!(
        JsString::from(value.to_json(&mut context).unwrap().unwrap().to_string()),
        json_string
    );
}

#[test]
fn test_json_module_reexport_with_attributes() {
    struct TestModuleLoader(JsString);
    impl ModuleLoader for TestModuleLoader {
        fn load_imported_module(
            self: Rc<Self>,
            _referrer: Referrer,
            request: boa_engine::module::ModuleRequest,
            context: &RefCell<&mut Context>,
        ) -> impl Future<Output = JsResult<Module>> {
            assert_eq!(request.specifier().to_std_string_escaped(), "basic");

            let type_attr = request
                .get_attribute("type")
                .expect("should have type attribute");
            assert_eq!(type_attr.to_std_string_escaped(), "json");

            let src = self.0.clone();
            future::ready(Ok(
                Module::parse_json(src, &mut context.borrow_mut()).unwrap()
            ))
        }
    }

    let json_string = js_string!(r#"{"re":"export"}"#);
    let mut context = Context::builder()
        .module_loader(Rc::new(TestModuleLoader(json_string.clone())))
        .build()
        .unwrap();

    let source = Source::from_bytes(
        b"
        export { default as json } from 'basic' with { type: 'json' };
    ",
    );

    let module = Module::parse(source, None, &mut context).unwrap();
    let promise = module.load_link_evaluate(&mut context);
    context.run_jobs().unwrap();

    assert_eq!(
        promise.state(),
        PromiseState::Fulfilled(boa_engine::JsValue::undefined())
    );

    let json = module
        .namespace(&mut context)
        .get(js_string!("json"), &mut context)
        .unwrap();

    assert_eq!(
        JsString::from(json.to_json(&mut context).unwrap().unwrap().to_string()),
        json_string
    );
}

#[test]
fn test_dynamic_import_invalid_options() {
    struct TestModuleLoader;
    impl ModuleLoader for TestModuleLoader {
        async fn load_imported_module(
            self: Rc<Self>,
            _referrer: Referrer,
            _request: boa_engine::module::ModuleRequest,
            _context: &RefCell<&mut Context>,
        ) -> JsResult<Module> {
            panic!("Module loading should not be triggered for invalid options");
        }
    }

    let mut context = Context::builder()
        .module_loader(Rc::new(TestModuleLoader))
        .build()
        .unwrap();

    let source = Source::from_bytes(
        b"
        export let p = import('basic', 'invalid-option-string');
    ",
    );

    let module = Module::parse(source, None, &mut context).unwrap();
    let promise = module.load_link_evaluate(&mut context);
    context.run_jobs().unwrap();

    match promise.state() {
        PromiseState::Fulfilled(_) => {}
        _ => panic!("Module evaluation failed"),
    }

    // Get the exported promise 'p'
    let p = module
        .namespace(&mut context)
        .get(js_string!("p"), &mut context)
        .unwrap();

    let p_obj = p.as_promise().unwrap();
    context.run_jobs().unwrap();

    match p_obj.state() {
        PromiseState::Rejected(e) => {
            let error = e.as_object().unwrap();
            let name = error.get(js_string!("name"), &mut context).unwrap();
            assert_eq!(name.as_string().unwrap(), js_string!("TypeError"));
        }
        state => panic!("Dynamic import should be rejected with TypeError, got {state:?}"),
    }
}

#[test]
fn test_dynamic_import_non_string_attribute_value() {
    struct TestModuleLoader;
    impl ModuleLoader for TestModuleLoader {
        async fn load_imported_module(
            self: Rc<Self>,
            _referrer: Referrer,
            _request: boa_engine::module::ModuleRequest,
            _context: &RefCell<&mut Context>,
        ) -> JsResult<Module> {
            panic!("Module loading should not be triggered for invalid attribute values");
        }
    }

    let mut context = Context::builder()
        .module_loader(Rc::new(TestModuleLoader))
        .build()
        .unwrap();

    let source = Source::from_bytes(
        b"
        export let p = import('basic', { with: { type: 123 } });
    ",
    );

    let module = Module::parse(source, None, &mut context).unwrap();
    let promise = module.load_link_evaluate(&mut context);
    context.run_jobs().unwrap();

    match promise.state() {
        PromiseState::Fulfilled(_) => {}
        _ => panic!("Module evaluation failed"),
    }

    let p = module
        .namespace(&mut context)
        .get(js_string!("p"), &mut context)
        .unwrap();

    let p_obj = p.as_promise().unwrap();
    context.run_jobs().unwrap();

    match p_obj.state() {
        PromiseState::Rejected(e) => {
            let error = e.as_object().unwrap();
            let name = error.get(js_string!("name"), &mut context).unwrap();
            assert_eq!(name.as_string().unwrap(), js_string!("TypeError"));
            let message = error.get(js_string!("message"), &mut context).unwrap();
            assert_eq!(
                message.as_string().unwrap(),
                js_string!("import attribute value must be a string")
            );
        }
        state => panic!("Dynamic import should be rejected with TypeError, got {state:?}"),
    }
}

#[test]
fn test_dynamic_import_symbol_key() {
    struct TestModuleLoader(JsString);
    impl ModuleLoader for TestModuleLoader {
        fn load_imported_module(
            self: Rc<Self>,
            _referrer: Referrer,
            request: boa_engine::module::ModuleRequest,
            context: &RefCell<&mut Context>,
        ) -> impl Future<Output = JsResult<Module>> {
            assert_eq!(request.specifier().to_std_string_escaped(), "basic");

            // Verify attributes were passed correctly (symbol key should be ignored)
            assert!(request.get_attribute("type").is_none());

            let src = self.0.clone();
            future::ready(Ok(
                Module::parse_json(src, &mut context.borrow_mut()).unwrap()
            ))
        }
    }

    let json_content = js_string!(r#"{"ignore":"symbol"}"#);
    let mut context = Context::builder()
        .module_loader(Rc::new(TestModuleLoader(json_content.clone())))
        .build()
        .unwrap();

    let source = Source::from_bytes(
        b"
        let sym = Symbol('type');
        export let p = import('basic', { with: { [sym]: 'json' } });
    ",
    );

    let module = Module::parse(source, None, &mut context).unwrap();
    let promise = module.load_link_evaluate(&mut context);
    context.run_jobs().unwrap();

    match promise.state() {
        PromiseState::Fulfilled(_) => {}
        _ => panic!("Module evaluation failed"),
    }

    let p = module
        .namespace(&mut context)
        .get(js_string!("p"), &mut context)
        .unwrap();

    let p_obj = p.as_promise().unwrap();
    context.run_jobs().unwrap();

    match p_obj.state() {
        PromiseState::Fulfilled(module_ns) => {
            let default_export = module_ns
                .as_object()
                .unwrap()
                .get(js_string!("default"), &mut context)
                .unwrap();

            assert_eq!(
                JsString::from(
                    default_export
                        .to_json(&mut context)
                        .unwrap()
                        .unwrap()
                        .to_string()
                ),
                json_content
            );
        }
        PromiseState::Rejected(e) => {
            panic!(
                "Dynamic import failed: {:?}",
                e.to_string(&mut context).unwrap()
            );
        }
        PromiseState::Pending => panic!("Dynamic import is still pending"),
    }
}

/// Modules by name, linked to each other without a loader's jobs.
fn graph(sources: &[(&str, &str)], context: &mut Context) -> Vec<Module> {
    let modules: Vec<Module> = sources
        .iter()
        .map(|(name, source)| {
            let source = Source::from_bytes(source).with_path(name.as_ref());
            Module::parse(source, None, context).unwrap()
        })
        .collect();
    for module in &modules {
        let requests: Vec<_> = module.requested_modules().cloned().collect();
        for request in requests {
            let name = request.specifier().to_std_string_escaped();
            let index = sources.iter().position(|(other, _)| *other == name);
            module.set_requested_module(request, modules[index.unwrap()].clone());
        }
    }
    modules
}

fn log(context: &mut Context) -> String {
    let log = context.eval(Source::from_bytes("log.join()")).unwrap();
    log.to_string(context).unwrap().to_std_string_escaped()
}

/// Evaluates the first of `sources`, and returns what they log.
fn run_graph(sources: &[(&str, &str)]) -> (PromiseState, String) {
    let context = &mut Context::default();
    context.eval(Source::from_bytes("var log = []")).unwrap();
    let modules = graph(sources, context);
    modules[0].link(context).unwrap();
    let promise = modules[0].evaluate(context).unwrap();
    context.run_jobs().unwrap();
    (promise.state(), log(context))
}

#[test]
fn hosts_can_load_modules_themselves() {
    let (state, log) = run_graph(&[
        (
            "a",
            "import { b } from 'b'; import 'c'; export const a = 1; log.push('a' + b())",
        ),
        (
            "b",
            "import { a } from 'a'; export function b() { return a } log.push('b')",
        ),
        ("c", "import 'b'; log.push('c')"),
    ]);
    assert!(matches!(state, PromiseState::Fulfilled(_)));
    assert_eq!(log, "b,c,a1");
}

#[test]
fn cycles_wait_for_each_modules_own_dependencies() {
    let (state, log) = run_graph(&[
        (
            "a",
            "import 'b'; import 'slow'; import 'slower'; log.push('a')",
        ),
        ("b", "import 'a'; import 'slow'; log.push('b')"),
        ("slow", "await 0; log.push('slow')"),
        ("slower", "await 0; await 0; await 0; log.push('slower')"),
    ]);
    assert!(matches!(state, PromiseState::Fulfilled(_)));
    assert_eq!(log, "slow,b,slower,a");
}

#[test]
fn what_waits_for_a_module_hears_of_its_own_error() {
    let (state, log) = run_graph(&[
        ("a", "import 'b'; log.push('a')"),
        ("b", "import 'slow'; log.push('b'); throw 'broken'"),
        ("slow", "await 0; log.push('slow')"),
    ]);
    let PromiseState::Rejected(reason) = state else {
        panic!("{state:?}");
    };
    assert_eq!(reason, js_string!("broken").into());
    assert_eq!(log, "slow,b");
}

#[test]
fn modules_can_be_evaluated_again_while_they_wait() {
    let context = &mut Context::default();
    context.eval(Source::from_bytes("var log = []")).unwrap();
    let modules = graph(
        &[
            ("a", "import 'b'; log.push('a')"),
            ("b", "import 'c'; await 0; log.push('b')"),
            ("c", "import 'b'; log.push('c')"),
        ],
        context,
    );
    modules[0].link(context).unwrap();
    let promises: Vec<_> = modules
        .iter()
        .chain(&modules)
        .map(|module| module.evaluate(context).unwrap())
        .collect();
    context.run_jobs().unwrap();
    for promise in promises {
        assert!(matches!(promise.state(), PromiseState::Fulfilled(_)));
    }
    assert_eq!(log(context), "c,b,a");
}

#[test]
fn missing_exports_say_where() {
    let context = &mut Context::default();
    let modules = graph(
        &[("a", "import { x } from 'b'"), ("b", "export const y = 1")],
        context,
    );
    let error = modules[0].link(context).unwrap_err().to_string();
    assert!(
        error.contains("could not find export `x` of `b`, imported by `a`"),
        "{error}"
    );
}

#[test]
fn long_chains_of_imports_do_not_overflow_the_stack() {
    std::thread::Builder::new()
        .stack_size(16 << 20)
        .spawn(|| {
            let context = &mut Context::default();
            context.runtime_limits_mut().set_native_stack_limit(4 << 20);
            let names: Vec<String> = (0..20_000).map(|i| i.to_string()).collect();
            let sources: Vec<String> = (1..=20_000)
                .map(|i| {
                    if i < 20_000 {
                        format!("import '{i}'")
                    } else {
                        String::new()
                    }
                })
                .collect();
            let sources: Vec<(&str, &str)> = names
                .iter()
                .zip(&sources)
                .map(|(name, source)| (name.as_str(), source.as_str()))
                .collect();
            let modules = graph(&sources, context);
            let error = modules[0].link(context).unwrap_err();
            assert!(error.as_engine().is_some(), "{error}");
        })
        .expect("a thread")
        .join()
        .expect("it stops in time");
}

#[test]
fn hosts_can_do_dynamic_imports() {
    struct Loader;
    impl ModuleLoader for Loader {
        fn load_imported_module(
            self: Rc<Self>,
            _: Referrer,
            _: boa_engine::module::ModuleRequest,
            _: &RefCell<&mut Context>,
        ) -> impl Future<Output = JsResult<Module>> {
            future::ready(Err(boa_engine::JsNativeError::typ().into()))
        }

        fn import_dynamically(
            self: Rc<Self>,
            referrer: Referrer,
            request: boa_engine::module::ModuleRequest,
            context: &mut Context,
        ) -> Option<boa_engine::object::builtins::JsPromise> {
            assert_eq!(referrer.path().unwrap(), std::path::Path::new("main"));
            let specifier = request.specifier().clone();
            Some(boa_engine::object::builtins::JsPromise::resolve(specifier, context).unwrap())
        }
    }
    let context = &mut Context::builder()
        .module_loader(Rc::new(Loader))
        .build()
        .unwrap();
    let source = "var got; import('x').then((value) => { got = value })";
    let source = Source::from_bytes(source).with_path("main".as_ref());
    context.eval(source).unwrap();
    context.run_jobs().unwrap();
    let got = context.eval(Source::from_bytes("got")).unwrap();
    assert_eq!(got, js_string!("x").into());
}
