def build_llm_prompt(user_content, context, tool_output):
    return f"Prompt: {user_content} | Context: {context} | ToolOutput: {tool_output}"

def llm_generate(prompt_payload):
    return f"Yo! Response generated for: {prompt_payload}"

def generate_response(request_object, augmented_context, tool_result=None):
    """
    Input: Original request, AugmentedContext, and optional ToolResult.
    Output: Final natural language response text delivered back to the user interface.
    """
    prompt_payload = build_llm_prompt(
        user_content=request_object["content"],
        context=augmented_context,
        tool_output=tool_result
    )
    
    final_response = llm_generate(prompt_payload)
    return final_response
