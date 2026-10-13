#[allow(unused_imports)]
use super::*;

pub struct FunctionRegistry {
    pub(super) sigs: HashMap<String, CallSig>,
}

impl FunctionRegistry {
    pub fn build_with_providers(
        functions: &[FunctionDef],
        providers: &[runinator_models::providers::ProviderMetadata],
    ) -> Self {
        let mut registry = Self::build(functions);
        registry.add_providers(providers);
        registry.compute_effectfulness(functions);
        registry
    }
    /// Provider/package call signatures share the same argument and effect contract as actions.
    pub fn add_providers(&mut self, providers: &[runinator_models::providers::ProviderMetadata]) {
        for provider in providers {
            for action in &provider.actions {
                let mut names = vec![format!("{}.{}", provider.name, action.function_name)];
                if provider.name == "std"
                    && runinator_compute::intrinsic_effect(&action.function_name)
                        == runinator_models::invocation::EffectClass::Durable
                    && !self.is_user(&action.function_name)
                {
                    names.push(action.function_name.clone());
                }
                for name in names {
                    self.sigs.insert(
                        name,
                        CallSig {
                            params: action
                                .parameters
                                .iter()
                                .map(|parameter| ParamSig {
                                    name: parameter.name.clone(),
                                    optional: !parameter.required,
                                    default: None,
                                })
                                .collect(),
                            is_user: false,
                            effectful: true,
                            provider: true,
                        },
                    );
                }
            }
        }
    }

    /// build the registry from the document's functions plus the generated intrinsic catalog. the
    /// caller has already rejected duplicate/shadowing names via `duplicate_errors`.
    pub fn build(functions: &[FunctionDef]) -> Self {
        let mut sigs = HashMap::new();
        // native intrinsics first; a user function with the same name overrides in the map but is
        // rejected separately by `duplicate_errors`, so this never masks a real intrinsic.
        for action in runinator_compute::intrinsic_catalog() {
            let params = action
                .parameters
                .iter()
                .map(|param| ParamSig {
                    name: param.name.clone(),
                    optional: !param.required,
                    default: None,
                })
                .collect();
            // an intrinsic's effectfulness is its metadata `pure` bit, the single source of truth
            // shared with the runtime; the front end never re-enumerates pure/effectful names.
            sigs.insert(
                action.function_name.clone(),
                CallSig {
                    params,
                    is_user: false,
                    effectful: !action.pure,
                    provider: false,
                },
            );
        }
        for def in functions {
            let params = def
                .params
                .iter()
                .map(|param| ParamSig {
                    name: param.name.clone(),
                    optional: param.optional || param.default.is_some(),
                    default: param.default.clone(),
                })
                .collect();
            sigs.insert(
                def.name.clone(),
                CallSig {
                    params,
                    is_user: true,
                    effectful: false,
                    provider: false,
                },
            );
        }
        let mut registry = Self { sigs };
        registry.compute_effectfulness(functions);
        registry
    }

    /// mark each user function effectful when its body is effectful given the current flags, to a
    /// fixpoint. effectfulness only ever flips false->true, so iterating until stable converges and
    /// naturally propagates transitively (a function calling an effectful function becomes effectful).
    pub(super) fn compute_effectfulness(&mut self, functions: &[FunctionDef]) {
        loop {
            let mut changed = false;
            for def in functions {
                if self.is_effectful(&def.name) {
                    continue;
                }
                if crate::purity::fn_body_is_effectful(&def.body, self) {
                    if let Some(sig) = self.sigs.get_mut(&def.name) {
                        sig.effectful = true;
                    }
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
    }

    /// whether `name` is callable (intrinsic or user function).
    pub(crate) fn knows(&self, name: &str) -> bool {
        self.sigs.contains_key(name) || runinator_compute::is_known_intrinsic(name)
    }

    /// whether `name` is a user-defined function.
    pub(crate) fn is_user(&self, name: &str) -> bool {
        self.sigs.get(name).is_some_and(|sig| sig.is_user)
    }

    /// whether `name` is a known callable classified as effectful: a non-pure intrinsic (per its
    /// metadata) or a user function whose body is effectful. an unknown name is not "known
    /// effectful" here; callers that must route unknowns to the worker gate on `knows` first.
    pub(crate) fn is_effectful(&self, name: &str) -> bool {
        self.sigs.get(name).is_some_and(|sig| sig.effectful)
    }

    /// resolve a call's positional + named arguments into a single positional list in parameter
    /// order, filling user-function defaults for omitted optionals. errors on unknown/duplicate
    /// keyword names, a positional/keyword collision, a missing required argument, or an omitted
    /// non-trailing argument. a call to an unknown-signature name passes its positional args through
    /// (the unknown name is reported elsewhere).
    pub fn resolve_args(
        &self,
        name: &str,
        positional: &[Expr],
        named: &[(String, Expr)],
    ) -> Result<Vec<Expr>, String> {
        let Some(sig) = self.sigs.get(name) else {
            if !named.is_empty() {
                return Err(format!(
                    "'{name}' has no known signature, so keyword arguments are not allowed"
                ));
            }
            return Ok(positional.to_vec());
        };
        if sig.provider {
            if positional.len() > sig.params.len() {
                return Err(format!("'{name}' has too many positional arguments"));
            }
            let mut supplied: std::collections::BTreeSet<_> = (0..positional.len()).collect();
            for (label, _) in named {
                let index = sig
                    .params
                    .iter()
                    .position(|parameter| &parameter.name == label)
                    .ok_or_else(|| format!("'{name}' has no parameter named '{label}'"))?;
                if !supplied.insert(index) {
                    return Err(format!(
                        "argument '{label}' is already supplied to '{name}'"
                    ));
                }
            }
            for (index, parameter) in sig.params.iter().enumerate() {
                if !parameter.optional && !supplied.contains(&index) {
                    return Err(format!(
                        "'{name}' is missing required argument '{}'",
                        parameter.name
                    ));
                }
            }
            return Ok(positional
                .iter()
                .cloned()
                .chain(named.iter().map(|(_, argument)| argument.clone()))
                .collect());
        }
        if positional.len() > sig.params.len() {
            return Err(format!(
                "'{name}' takes at most {} argument(s), got {}",
                sig.params.len(),
                positional.len() + named.len()
            ));
        }
        // slot[i] = the expression bound to parameter i (positional first, then keyword).
        let mut slots: Vec<Option<Expr>> = sig.params.iter().map(|_| None).collect();
        for (index, arg) in positional.iter().enumerate() {
            slots[index] = Some(arg.clone());
        }
        for (key, value) in named {
            let Some(index) = sig.params.iter().position(|param| &param.name == key) else {
                return Err(format!("'{name}' has no parameter named '{key}'"));
            };
            if slots[index].is_some() {
                return Err(format!("argument '{key}' is already supplied to '{name}'"));
            }
            slots[index] = Some(value.clone());
        }
        // fill defaults, then require that every gap is trailing (positional args have no holes).
        let mut resolved = Vec::with_capacity(slots.len());
        for (param, slot) in sig.params.iter().zip(slots) {
            match slot {
                Some(value) => resolved.push(value),
                None => match &param.default {
                    Some(default) => resolved.push(default.clone()),
                    None if param.optional => break,
                    None => {
                        return Err(format!(
                            "'{name}' is missing required argument '{}'",
                            param.name
                        ));
                    }
                },
            }
        }
        // a required/defaulted parameter after the truncation point is an illegal middle gap.
        let provided = resolved.len();
        if let Some(param) = sig.params.get(provided)
            && (!param.optional || param.default.is_some())
        {
            return Err(format!(
                "'{name}' cannot omit non-trailing argument '{}'",
                param.name
            ));
        }
        if provided < sig.required_count() {
            return Err(format!("'{name}' is missing required arguments"));
        }
        Ok(resolved)
    }

    pub fn provider_parameter_names(&self, name: &str) -> Option<Vec<String>> {
        self.sigs
            .get(name)
            .filter(|signature| signature.provider)
            .map(|signature| {
                signature
                    .params
                    .iter()
                    .map(|parameter| parameter.name.clone())
                    .collect()
            })
    }
}
