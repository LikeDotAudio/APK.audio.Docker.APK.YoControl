def extract_params(entities):
    return entities

def orchestrate_task(processed_intent, augmented_context, tool_registry):
    """
    Input: ProcessedIntent, AugmentedContext, tool registry.
    Output: ExecutionPlan determining whether to invoke a tool or pass directly to the LLM.
    """
    intent = processed_intent["intent"]
    
    if intent in tool_registry:
        return {
            "action": "EXECUTE_TOOL",
            "tool_name": tool_registry[intent]["name"],
            "parameters": extract_params(processed_intent["entities"])
        }
    else:
        return {
            "action": "GENERATE_RESPONSE",
            "context": augmented_context
        }
