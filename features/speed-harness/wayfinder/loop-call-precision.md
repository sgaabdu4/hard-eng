# Loop-call and nested-read precision

Type: research
Status: open
Assignee: none
Blocked by: none

## Question

On real code, how many hits of a draft rule for parallel N+1 (Prisma, Drizzle), per-record Appwrite and Supabase calls, and Supabase nested `child(*)` reads are true, checked against counted queries? A rule ships only if its precision is high enough to block without a false fail; otherwise slice 10's count metric carries these cases.
