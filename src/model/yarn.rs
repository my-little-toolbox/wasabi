//! Front d'un projet JavaScript compilé par Yarn : bouton de la barre
//! d'outils à la racine d'un projet qui a un `yarn.lock`.
//!
//! Le bouton compile (`yarn build`) par défaut ; sa liste le fait passer en
//! surveillance (`yarn watch`), où il montre « Arrêter » tant que la
//! surveillance tourne et « Surveiller » sinon. Revenir à la compilation
//! arrête la surveillance avant de compiler.

/// Script du `package.json` lancé par `yarn <script>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Script {
    #[default]
    Build,
    Watch,
}

impl Script {
    /// Nom du script : `yarn build`, `yarn watch`.
    pub fn name(self) -> &'static str {
        match self {
            Script::Build => "build",
            Script::Watch => "watch",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Script::Build => "Compiler",
            Script::Watch => "Surveiller",
        }
    }
}

/// Demande faite par le bouton ou sa liste.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum YarnRequest {
    /// Passe dans ce mode et lance le script (arrête d'abord une
    /// surveillance en cours).
    Run(Script),
    /// Arrête la surveillance ; le mode reste « surveiller ».
    Stop,
}

/// Ce que montre le bouton.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    Build,
    Watch,
    Stop,
}

/// État de Yarn pour un projet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct YarnStatus {
    /// Mode choisi dans la liste (compiler par défaut).
    pub mode: Script,
    /// Script en cours.
    pub running: Option<Script>,
}

impl YarnStatus {
    pub fn face(self) -> Face {
        match (self.running, self.mode) {
            (Some(Script::Watch), _) => Face::Stop,
            (Some(Script::Build), _) | (None, Script::Build) => Face::Build,
            (None, Script::Watch) => Face::Watch,
        }
    }

    /// Effet d'un clic sur le bouton ; `None` : inactif (compilation en
    /// cours).
    pub fn click(self) -> Option<YarnRequest> {
        match (self.running, self.mode) {
            (Some(Script::Build), _) => None,
            (Some(Script::Watch), _) => Some(YarnRequest::Stop),
            (None, mode) => Some(YarnRequest::Run(mode)),
        }
    }

    /// Effet d'une entrée de la liste ; `None` : grisée.
    pub fn choose(self, script: Script) -> Option<YarnRequest> {
        match (self.running, script) {
            (Some(Script::Build), _) | (Some(Script::Watch), Script::Watch) => None,
            _ => Some(YarnRequest::Run(script)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(mode: Script, running: Option<Script>) -> YarnStatus {
        YarnStatus { mode, running }
    }

    #[test]
    fn builds_by_default() {
        let idle = YarnStatus::default();
        assert_eq!(idle.face(), Face::Build);
        assert_eq!(idle.click(), Some(YarnRequest::Run(Script::Build)));
    }

    #[test]
    fn a_running_build_disables_everything() {
        for mode in [Script::Build, Script::Watch] {
            let building = status(mode, Some(Script::Build));
            assert_eq!(building.face(), Face::Build);
            assert_eq!(building.click(), None);
            assert_eq!(building.choose(Script::Build), None);
            assert_eq!(building.choose(Script::Watch), None);
        }
    }

    #[test]
    fn watch_shows_stop_then_watch() {
        let watching = status(Script::Watch, Some(Script::Watch));
        assert_eq!(watching.face(), Face::Stop);
        assert_eq!(watching.click(), Some(YarnRequest::Stop));
        // Revenir à la compilation reste possible pendant la surveillance.
        assert_eq!(
            watching.choose(Script::Build),
            Some(YarnRequest::Run(Script::Build))
        );
        assert_eq!(watching.choose(Script::Watch), None);

        let stopped = status(Script::Watch, None);
        assert_eq!(stopped.face(), Face::Watch);
        assert_eq!(stopped.click(), Some(YarnRequest::Run(Script::Watch)));
    }
}
