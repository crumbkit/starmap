# frozen_string_literal: true

require_relative "test_helper"

# A problem with a secret's one-password reference names the field and what
# is wrong, and never quotes the reference, as the Rust parser does. The
# Rust message also names the line, which the gem cannot, because its TOML
# reader gives no positions.
class SecretReferenceTest < Minitest::Test
  FIELD = "`variables.SHELF_TOKEN.bind.one-password`"

  MALFORMED = {
    "acme-vault/harness-client/password" => "does not start with op://",
    "op://acme-vault/harness-client" => "has 2 parts after op://",
    "op://acme-vault/harness-client/login/extra/password" => "has 5 parts after op://",
    "op://acme-vault//harness-client" => "has an empty part",
    "op://acme-vault/harness\\tclient/password" => "has a control character"
  }.freeze

  def spec(reference)
    <<~TOML
      [variables.SHELF_TOKEN]
      purpose = "The token."
      type = "string"
      unset = "required"
      show = "withheld"
      source = "secret"
      bind = { one-password = "#{reference}" }
    TOML
  end

  def problems(text)
    error = assert_raises(Starmap::SpecError) { Starmap::Spec.parse(text) }
    error.problems
  end

  def test_a_malformed_reference_names_its_field_and_problem_without_quoting_it
    MALFORMED.each do |reference, says|
      problem, = problems(spec(reference))

      assert_equal :bad_value, problem.kind, reference
      assert_includes problem.message, FIELD
      assert_includes problem.message, says
      refute_includes problem.message, "harness"
    end
  end

  def test_a_reference_that_ends_in_a_guess_mark_names_its_field_without_quoting_it
    problem, = problems(spec("op://acme-vault/harness-client/password?"))

    assert_equal :guess, problem.kind
    assert_includes problem.message, FIELD
    refute_includes problem.message, "harness"
  end

  def test_a_well_formed_reference_of_three_or_four_parts_parses
    ["op://acme-vault/harness-client/password", "op://acme vault/harness client/login/pass word"].each do |reference|
      variable = Starmap::Spec.parse(spec(reference)).variables.first
      bind = variable.last.source.bind

      assert_equal [["one-password", reference]], bind
    end
  end
end
