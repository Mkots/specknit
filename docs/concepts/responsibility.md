# What specknit is responsible for

specknit manages requirements whose fulfillment can be traced to code or tests in the project. For example, the
constitution of a shop can say that a customer gets at most one marketing email a week. If only a hosted CRM enforces that,
specknit cannot verify it: the rule guides decisions, and the CRM stays responsible for its settings. That the shop
passes each withdrawn consent on to the CRM is different. The project implements this contract, so it can be a requirement
with an ID, code and tests. specknit does not connect to external services, and a clean trace says nothing about them.
