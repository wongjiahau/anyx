---
title: "USING delimits GET and supplies the bind"
date: 2026-12-01
id: l-efa755c1
scope: repo
status: active
src: agent
---

- `USING (bind) IN body` marks the scope of `GET (action)`. A keyword
  keeps ordinary symbols available for user-defined names. The `IN`
  operand already delimits the scope, so custom brackets are unnecessary.
- The bind function is explicit. A two-hole mixfix section supplies an
  ordinary call with fresh implicit arguments for each lift, which lets
  a single Result sequence consume actions with different success types.
- Lowering collects actions depth-first, left to right. It wraps the
  remaining body in a fresh continuation for each action. Separately
  evaluated bodies such as match branches have their own lift boundary.
- `LAMBDA parameter IS body` names the parameter of an existing kernel
  lambda. Its expected function type supplies the parameter type, and the
  existing termination check descends into the body.
