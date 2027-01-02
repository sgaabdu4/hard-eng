use hard_eng::delicate::is_delicate;

#[test]
fn a_path_with_a_word_for_rights_payments_or_data_is_delicate() {
    for path in [
        "src/auth/index.ts",
        "src/webauthn/register.ts",
        "src/preauth.ts",
        "src/deauth.ts",
        "src/lib/APIAuth.ts",
        "lib/sign_in_page.dart",
        "src/SignIn.tsx",
        "app/userRoles.ts",
        "src/useSession.ts",
        "middleware.ts",
        "firestore.rules",
        "src/rbac.go",
        "src/checkout/total.ts",
        "src/pay.ts",
        "lib/InvoiceList.dart",
        "src/stripe-webhook.ts",
        "db/schema.ts",
        "supabase/seed.sql",
        "prisma/schema.prisma",
        "src/DBClient.ts",
        ".github/workflows/ci.yml",
        "src/oauth2.py",
        "src/pass%20word.ts",
        "src/guard.ts",
        "src/cookie.ts",
        "lib/crypto.dart",
        "src/tenant.ts",
        "src/privileges.go",
        "src/balance.ts",
        "src/couponCode.ts",
    ] {
        assert!(is_delicate(path), "{path}");
    }
}

#[test]
fn a_path_with_a_word_that_only_looks_like_one_is_not() {
    for path in [
        "src/display.ts",
        "src/authors/list.ts",
        "src/payload.ts",
        "src/controller.ts",
        "src/ordering.ts",
        "README.md",
        "src/button.tsx",
        "src/feedback.ts",
        "docs/syntax.md",
        "src/date.ts",
    ] {
        assert!(!is_delicate(path), "{path}");
    }
}
