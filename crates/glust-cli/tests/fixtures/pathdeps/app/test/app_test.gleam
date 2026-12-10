import app
import glust_text/words

pub fn title_test() {
  let assert "HELLO, ANN!" = app.title("ann")
}

pub fn transitive_dependency_test() {
  let assert 3 = words.count("a b c")
}
