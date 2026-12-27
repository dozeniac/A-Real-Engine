//! Processors, interactions and composites are written as short text with settings:
//! "dead zone(min=0.15, mode=radial)" or just "normalize".

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Step {
    pub name: String,
    pub settings: BTreeMap<String, String>,
}

impl Step {
    pub fn number(&self, name: &str, usual: f32) -> Result<f32, String> {
        let Some(text) = self.settings.get(name) else {
            return Ok(usual);
        };
        let number = text.parse().ok().filter(|number: &f32| number.is_finite());
        number.ok_or_else(|| {
            format!(
                "`{name}` of `{}` should be a number, not `{text}`",
                self.name
            )
        })
    }

    pub fn flag(&self, name: &str, usual: bool) -> Result<bool, String> {
        match self.settings.get(name).map(String::as_str) {
            None => Ok(usual),
            Some("true") => Ok(true),
            Some("false") => Ok(false),
            Some(text) => Err(format!(
                "`{name}` of `{}` should be true or false, not `{text}`",
                self.name
            )),
        }
    }

    /// One of several words. The first one is the usual one.
    pub fn choice<'a>(&self, name: &str, choices: &[&'a str]) -> Result<&'a str, String> {
        let Some(text) = self.settings.get(name) else {
            return Ok(choices[0]);
        };
        let found = choices.iter().find(|choice| *choice == text);
        found.copied().ok_or_else(|| {
            let choices = choices.join(", ");
            format!(
                "`{name}` of `{}` should be one of {choices}, not `{text}`",
                self.name
            )
        })
    }
}

impl TryFrom<String> for Step {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        let text = text.trim();
        let Some((name, rest)) = text.split_once('(') else {
            return Ok(Self {
                name: text.to_lowercase(),
                settings: BTreeMap::new(),
            });
        };
        let inside = rest.trim_end().strip_suffix(')');
        let inside = inside.ok_or_else(|| format!("a bracket is missing in `{text}`"))?;
        let settings = inside
            .split(',')
            .map(str::trim)
            .filter(|one| !one.is_empty());
        let settings = settings.map(|one| match one.split_once('=') {
            Some((name, value)) => (name.trim().to_lowercase(), value.trim().to_lowercase()),
            // "invert(y)"
            None => (one.to_lowercase(), "true".into()),
        });
        Ok(Self {
            name: name.trim().to_lowercase(),
            settings: settings.collect(),
        })
    }
}

impl std::str::FromStr for Step {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        text.to_string().try_into()
    }
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.name)?;
        if !self.settings.is_empty() {
            let settings = self.settings.iter();
            let settings: Vec<_> = settings
                .map(|(name, value)| format!("{name}={value}"))
                .collect();
            write!(f, "({})", settings.join(", "))?;
        }
        Ok(())
    }
}

impl From<Step> for String {
    fn from(step: Step) -> Self {
        step.to_string()
    }
}

/// A setting of a step, for tools.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Setting {
    pub name: &'static str,
    pub usual: &'static str,
    pub help: &'static str,
    /// The words that it can be. None for numbers and for true or false.
    pub choices: &'static [&'static str],
}

pub const fn setting(name: &'static str, usual: &'static str, help: &'static str) -> Setting {
    Setting {
        name,
        usual,
        help,
        choices: &[],
    }
}

/// One of a few words. The first one is the usual one.
pub const fn choice(
    name: &'static str,
    choices: &'static [&'static str],
    help: &'static str,
) -> Setting {
    Setting {
        name,
        usual: choices[0],
        help,
        choices,
    }
}

/// One kind of processor, interaction or composite, and how it is made.
pub struct Known<T: ?Sized> {
    pub help: &'static str,
    pub settings: &'static [Setting],
    pub(crate) make: fn(&Step) -> Result<std::sync::Arc<T>, String>,
}

/// All kinds by name. Games can add their own.
pub struct Register<T: ?Sized>(pub(crate) BTreeMap<&'static str, Known<T>>);

impl<T: ?Sized> Register<T> {
    pub fn add(
        &mut self,
        name: &'static str,
        help: &'static str,
        settings: &'static [Setting],
        make: fn(&Step) -> Result<std::sync::Arc<T>, String>,
    ) {
        let known = Known {
            help,
            settings,
            make,
        };
        self.0.insert(name, known);
    }

    pub fn iter(&self) -> impl Iterator<Item = (&'static str, &Known<T>)> {
        self.0.iter().map(|(name, known)| (*name, known))
    }

    /// Makes one, for tools that want to ask it something.
    pub fn made(&self, name: &str) -> Option<std::sync::Arc<T>> {
        self.make(&name.parse().ok()?).ok()
    }

    pub(crate) fn make(&self, step: &Step) -> Result<std::sync::Arc<T>, String> {
        let names = || self.0.keys().copied().collect::<Vec<_>>().join(", ");
        let known = self.0.get(&*step.name);
        let known = known.ok_or_else(|| format!("`{}` is not one of {}", step.name, names()))?;
        let is_known = |name: &str| known.settings.iter().any(|setting| setting.name == name);
        if let Some(wrong) = step.settings.keys().find(|name| !is_known(name)) {
            return Err(format!("`{}` has no setting `{wrong}`", step.name));
        }
        (known.make)(step)
    }
}
