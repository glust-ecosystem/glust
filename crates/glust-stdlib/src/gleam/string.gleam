import gleam/order.{type Order}
import gleam/list
import gleam/option.{type Option, Some, None}

pub fn concat(strings: List(String)) -> String {
  todo
}

pub fn length(string: String) -> Int {
  todo
}

pub fn byte_size(string: String) -> Int {
  todo
}

pub fn is_empty(string: String) -> Bool {
  todo
}

pub fn starts_with(string: String, prefix: String) -> Bool {
  todo
}

pub fn ends_with(string: String, suffix: String) -> Bool {
  todo
}

pub fn contains(does string: String, contain substring: String) -> Bool {
  todo
}

pub fn trim(string: String) -> String {
  todo
}

pub fn trim_start(string: String) -> String {
  todo
}

pub fn trim_end(string: String) -> String {
  todo
}

pub fn replace(in string: String, each pattern: String, with replacement: String) -> String {
  todo
}

pub fn split(string: String, on separator: String) -> List(String) {
  todo
}

pub fn uppercase(string: String) -> String {
  todo
}

pub fn lowercase(string: String) -> String {
  todo
}

pub fn reverse(string: String) -> String {
  todo
}

pub fn at(string: String, index: Int) -> Option(String) {
  todo
}

pub fn substring(string: String, start: Int, end: Int) -> String {
  todo
}
pub fn join(strings: List(String), with separator: String) -> String {
  todo
}

pub fn compare(a: String, b: String) -> Order {
  todo
}

pub fn repeat(string: String, times times: Int) -> String {
  todo
}

pub fn pad_start(string: String, to desired_length: Int, with pad_string: String) -> String {
  todo
}

pub fn pad_end(string: String, to desired_length: Int, with pad_string: String) -> String {
  todo
}

pub fn drop_start(from string: String, up_to num_graphemes: Int) -> String {
  todo
}

pub fn drop_end(from string: String, up_to num_graphemes: Int) -> String {
  todo
}

pub fn slice(from string: String, at_index idx: Int, length len: Int) -> String {
  todo
}

pub fn split_once(string: String, on substring: String) -> Result(#(String, String), Nil) {
  todo
}

pub fn first(string: String) -> Result(String, Nil) {
  todo
}

pub fn last(string: String) -> Result(String, Nil) {
  todo
}

pub fn capitalise(string: String) -> String {
  todo
}

pub fn append(to first: String, suffix second: String) -> String {
  todo
}

pub fn to_graphemes(string: String) -> List(String) {
  todo
}

pub fn crop(from string: String, before substring: String) -> String {
  todo
}

pub fn inspect(term: anything) -> String {
  todo
}

pub fn pop_grapheme(string: String) -> Result(#(String, String), Nil) {
  todo
}

pub fn to_utf_codepoints(string: String) -> List(UtfCodepoint) {
  todo
}

pub fn from_utf_codepoints(utf_codepoints: List(UtfCodepoint)) -> String {
  todo
}

pub fn utf_codepoint(value: Int) -> Result(UtfCodepoint, Nil) {
  todo
}

pub fn utf_codepoint_to_int(cp: UtfCodepoint) -> Int {
  todo
}

pub fn to_option(string: String) -> Option(String) {
  todo
}
