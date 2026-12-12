//// A module constant used again after a pattern matched it (patch 0077).
pub type Mood {
  Calm
  Tense(level: Int)
}

pub type Scene {
  Scene(title: String, mood: Mood, words: Int)
}

const opening = Scene(title: "Dawn", mood: Calm, words: 120)

const limit = 3

pub fn title_and_words() -> #(String, Int) {
  let Scene(title: t, ..) = opening
  #(t, opening.words)
}

pub fn calmer() -> Scene {
  case opening {
    Scene(mood: Calm, ..) -> Scene(..opening, words: opening.words + 1)
    Scene(..) -> opening
  }
}

pub fn small() -> Int {
  case limit {
    3 -> limit + 1
    _ -> limit
  }
}
