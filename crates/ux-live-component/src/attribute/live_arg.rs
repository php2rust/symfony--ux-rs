//! Port of `Symfony\UX\LiveComponent\Attribute\LiveArg`: a parameter of a
//! `LiveAction` that receives an argument the frontend sends.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/Attribute/LiveArg.php

use crate::attribute::LiveComponentClass;

/// `#[LiveArg(name: ...)]`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LiveArg {
    /// `$name`: the name of the argument the `LiveAction` receives.
    pub name: Option<String>,
}

impl LiveArg {
    /// `new LiveArg($name)`.
    #[must_use]
    pub fn new(name: Option<&str>) -> Self {
        Self {
            name: name.map(str::to_owned),
        }
    }

    /// `liveArgs($component, $action)`: each parameter of `action` with a
    /// `#[LiveArg]`, in parameter order, and the name of the argument it
    /// receives (the parameter's name by default).
    #[must_use]
    pub fn live_args(component: &LiveComponentClass, action: &str) -> Vec<(String, String)> {
        let mut live_args: Vec<(String, String)> = Vec::new();
        let Some(method) = component
            .info
            .methods
            .iter()
            .find(|method| method.name.eq_ignore_ascii_case(action))
        else {
            return live_args;
        };
        for parameter in &method.parameters {
            for live_arg in component.live_args_of(&method.name, &parameter.name) {
                let name = live_arg
                    .name
                    .clone()
                    .unwrap_or_else(|| parameter.name.clone());
                // $liveArgs[$parameterName] = ...
                match live_args.iter_mut().find(|(p, _)| *p == parameter.name) {
                    Some((_, arg)) => *arg = name,
                    None => live_args.push((parameter.name.clone(), name)),
                }
            }
        }
        live_args
    }
}
